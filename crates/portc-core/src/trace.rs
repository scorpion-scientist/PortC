//! Decode run-local allocation epochs. Observations cannot authorize a rewrite.
use crate::{build, graph::Graph, hash, model::*, process::*, store::save};
use anyhow::{ensure, Context, Result};
use serde::Serialize;
use serde_json::{json, Value};
use std::{
    collections::{BTreeMap as Map, BTreeSet as Set},
    fs,
    io::{BufWriter, Write},
    path::{Path, PathBuf},
};

#[derive(Debug, Default, Serialize)]
struct Object {
    id: usize,
    kind: String,
    size: u64,
    created: u64,
    creator: String,
    released: Option<u64>,
    releaser: String,

    prior_at_address: Option<usize>,
    resized_from: Option<usize>,
    aliases: Set<String>,
    readers: Set<String>,
    writers: Set<String>,
    passed_to: Set<String>,
    returns: Set<String>,
    retained: Set<String>,
    last_access: u64,
    comparisons: usize,
    contiguous_writes: usize,
    obligations: Vec<String>,
    ownership: Vec<Plan>,
    #[serde(skip)]
    next_byte: u64,
}
#[derive(Debug, Serialize)]
struct Plan {
    policy: &'static str,
    result: &'static str,
    basis: &'static str,
}
impl Object {
    // Necessary constraints over the observed event sequence, never a proof
    // that all other executions satisfy this resource policy.
    fn policies(&self) -> Vec<Plan> {
        let other_release = self.releaser != self.creator;
        let returned = self.returns.contains(&self.creator);
        let check = |policy, conflict, basis| Plan {
            policy,
            basis,
            result: if self.released.is_none() || self.releaser == "resize" {
                "open"
            } else if conflict {
                "excluded"
            } else {
                "consistent_on_trace"
            },
        };
        vec![
            check(
                "creator_only",
                other_release || returned,
                "scope bound to creator, no return, creator must free",
            ),
            check(
                "return_transfer",
                !returned || !other_release,
                "creator returns a handle, another function releases it",
            ),
            check(
                "borrow_only",
                other_release || returned || !self.retained.is_empty(),
                "scoped borrows only, no retained stores or creator return",
            ),
            check(
                "delegated_release",
                !other_release,
                "a different function may release on the owner's behalf",
            ),
            Plan {
                policy: "arena_handle",
                result: "open",
                basis: "need generation, disposal, capacity and allocation failure contracts",
            },
        ]
    }
}
#[derive(Default)]
struct State {
    live: Map<u64, usize>,
    past: Map<u64, usize>,
    objects: Vec<Object>,
    frames: Vec<Vec<u64>>,
    unknown_releases: usize,
    denials: usize,
    growth: usize,
    edges: Map<(usize, u64), usize>,
    stores: Map<(usize, u64), (u64, u64)>,
    identity: usize,
    read_after_write: usize,
    static_retention: usize,
    unmapped: usize,
    arrivals: Vec<usize>,
    departures: Vec<usize>,
    linked: Set<usize>,
    cycle: bool,
    shared: bool,
}
type Ref = Option<(usize, u64)>;
fn label(x: Ref) -> String {
    x.map_or_else(|| "?".into(), |(i, d)| format!("O{i}+{d}"))
}
impl State {
    fn find(&self, v: u64) -> Ref {
        let (&a, &i) = self.live.range(..=v).next_back()?;
        (v - a < self.objects[i].size).then_some((i, v - a))
    }
    fn start(&mut self, a: u64, size: u64, kind: &str, index: u64, f: &str) -> Result<Ref> {
        if a == 0 {
            return Ok(None);
        }
        let id = self.objects.len();
        ensure!(
            !self.live.contains_key(&a),
            "duplicate live allocation at event {index}"
        );
        self.live.insert(a, id);
        self.objects.push(Object {
            id,
            kind: kind.into(),
            size,
            created: index,
            creator: f.into(),
            prior_at_address: self.past.get(&a).copied(),
            ..Object::default()
        });
        if kind == "stack" {
            self.frames
                .last_mut()
                .context("stack outside frame")?
                .push(a);
        }
        if kind == "heap" {
            self.arrivals.push(id)
        }
        Ok(Some((id, 0)))
    }
    fn close(&mut self, a: u64, index: u64, f: &str) {
        if a == 0 {
            return;
        }
        if let Some(i) = self.live.remove(&a) {
            let obj = &mut self.objects[i];
            obj.released = Some(index);
            obj.releaser = f.into();
            self.past.insert(a, i);
            if obj.kind == "heap" {
                self.departures.push(i);
            }
        } else {
            self.unknown_releases += 1;
        }
    }
    // Intervals are disjoint. A partially overwritten definition ceases
    // to explain an entire read. Remove old pointer edges on byte writes too.
    fn write(&mut self, id: usize, off: u64, width: u64, event: u64) {
        if width == 0 {
            return;
        }
        let end = off.saturating_add(width);
        let begin = self
            .stores
            .range((id, 0)..=(id, off))
            .next_back()
            .filter(|((_, start), (bytes, _))| start.saturating_add(*bytes) > off)
            .map_or(off, |((_, start), _)| *start);
        let old = self
            .stores
            .range((id, begin)..(id, end))
            .map(|(key, _)| *key)
            .collect::<Vec<_>>();
        for key in old {
            self.stores.remove(&key);
            self.edges.remove(&key);
        }
        self.stores.insert((id, off), (width, event));
    }
    fn link(&mut self, a: usize, off: u64, b: usize) {
        self.edges.insert((a, off), b);
        self.linked.extend([a, b]);
        // Query the current graph only. Stop exploration at dead epochs.
        let mut pending = vec![b];
        let mut seen = Set::new();
        while let Some(x) = pending.pop() {
            if x == a {
                self.cycle = true;
                break;
            }
            if !seen.insert(x) || self.objects[x].released.is_some() {
                continue;
            }
            for (_, y) in self.edges.range((x, 0)..=(x, u64::MAX)) {
                pending.push(*y)
            }
        }
        if !self.shared {
            let mut parents = Set::new();
            for (&(x, _), &dst) in &self.edges {
                if dst == b && self.objects[x].released.is_none() {
                    parents.insert(x);
                    if parents.len() == 2 {
                        self.shared = true;
                        break;
                    }
                }
            }
        }
    }
    fn infer(&mut self) -> Value {
        let leaked = self
            .live
            .values()
            .filter(|&&i| self.objects[i].kind == "heap")
            .count();
        let mut options = BTreeMap::new();
        let sequential = self
            .objects
            .iter()
            .any(|o| o.kind == "heap" && o.contiguous_writes >= 2);
        if sequential || self.growth > 0 {
            options.insert(
                "Vec",
                if self.static_retention > 0 || self.identity > 0 {
                    "hold: alias retention or identity visible"
                } else if self.denials > 0 {
                    "hold: model allocation denial and logical capacity"
                } else {
                    "investigate contiguous storage and capacity"
                },
            );
        }
        if !self.linked.is_empty() {
            let items = |v: &[usize]| {
                v.iter()
                    .filter(|i| self.linked.contains(i))
                    .copied()
                    .collect::<Vec<_>>()
            };
            let (created, freed) = (items(&self.arrivals), items(&self.departures));
            if created.len() >= 2 && created == freed {
                options.insert(
                    "VecDeque",
                    if self.identity > 0 || self.static_retention > 0 {
                        "hold: identities observed"
                    } else {
                        "FIFO lifetime order only; verify extraction order and transfer"
                    },
                );
            }
            if self.shared || self.cycle || self.identity > 0 {
                options.insert("arena", "check generation tags across deletion and reuse");
            }
            if self.cycle {
                options.insert("strong Rc cycle", "exclude without explicit cycle teardown");
            }
        }
        for o in &mut self.objects {
            if o.kind != "heap" {
                continue;
            }
            o.ownership = o.policies();
            if o.released.is_none() {
                o.obligations
                    .push("no observed release; investigate escape or leak".into())
            }
            if !o.returns.is_empty() {
                o.obligations
                    .push("return may transfer ownership or only borrow".into())
            }
            if o.writers.len() > 1 {
                o.obligations
                    .push("sequence mutable borrows across functions".into())
            }
            if !o.retained.is_empty() {
                o.obligations
                    .push("retained alias must expire or resolve via stable handle".into())
            }
            if o.releaser == "resize" {
                o.obligations
                    .push("invalidate every alias on successful resize".into())
            }
        }
        let mut next = vec![];
        if self.growth > 0 && self.denials == 0 {
            next.push("force denial at the first successful growth and read old data")
        }
        if !self.linked.is_empty() {
            next.push("detach and reinsert the same element before disposal")
        }
        if self.shared {
            next.push("mutate through one parent, read through the other")
        }
        if self.cycle {
            next.push("delete and reuse a node, then check stale handle rejection without dereferencing it")
        }
        json!({"observed_objects":self.objects.len(),"heap_epochs":self.arrivals.len(),"live_heaps":leaked,"unknown_release":self.unknown_releases,"unmapped_accesses":self.unmapped,"resize_success":self.growth,"resize_denied":self.denials,"heap_comparisons":self.identity,"heap_links_seen":self.linked.len(),"cycle_seen":self.cycle,"multiple_parents_seen":self.shared,"static_retention":self.static_retention,"exact_key_links":self.read_after_write,"candidates":options,"next_probes":next,"approval":false})
    }
}
use std::collections::BTreeMap;
fn decode(bytes: &[u8], sites: &Map<u64, Vec<String>>, dest: &Path) -> Result<Value> {
    ensure!(bytes.len() >= 16, "missing trace header");
    let word = |x: &[u8]| u64::from_le_bytes(x.try_into().unwrap());
    let count = word(&bytes[..8]);
    let lost = word(&bytes[8..16]);
    ensure!(lost == 0, "trace lost {lost} events, unusable");
    ensure!(
        count <= 262144 && bytes.len() == 16 + count as usize * 40,
        "incomplete trace"
    );
    let mut timeline = crate::memory::timeline::Timeline::default();
    let mut state = State::default();
    let s = &mut state;
    let mut out = BufWriter::new(fs::File::create(dest.join("events.jsonl"))?);
    let mut hits = Set::new();
    for (p, row) in bytes[16..].chunks_exact(40).enumerate() {
        let index = (p + 1) as u64;
        let key = word(&row[..8]);
        let a = word(&row[8..16]);
        let b = word(&row[16..24]);
        let n = word(&row[24..32]);
        let info = sites.get(&key).context("unknown site ID")?;
        hits.insert(key);
        let (f, op) = (&info[2], info[3].as_str());
        let mut x = s.find(a);
        let mut y = None;
        let mut value = None;
        let mut previous = None;
        let mut writer = None;
        match op {
            "enter" => {
                s.frames.push(vec![]);
                x = None
            }
            "static" | "stack" | "malloc" | "calloc" => {
                let k = if op == "static" || op == "stack" {
                    op
                } else {
                    "heap"
                };
                x = s.start(a, b, k, index, f)?;
                value = Some(b);
            }
            "realloc" => {
                ensure!(
                    b != 0,
                    "zero-size realloc lifetime is implementation-dependent"
                );
                previous = s.find(n);
                value = Some(b);
                if a != 0 {
                    if n != 0 {
                        s.growth += 1;
                    }
                    s.close(n, index, "resize");
                    x = s.start(a, b, "heap", index, f)?;
                    if let Some((i, _)) = x {
                        s.objects[i].resized_from = previous.map(|v| v.0);
                    }
                } else {
                    s.denials += 1;
                    x = previous;
                }
            }
            "free" => s.close(a, index, f),
            "get" | "put" | "putp" | "getp" | "copy" | "fill" => {
                if matches!(op, "getp" | "putp" | "copy") {
                    y = s.find(b)
                } else {
                    value = Some(b)
                }
                if let Some((i, off)) = x {
                    let obj = &mut s.objects[i];
                    obj.last_access = index;
                    if matches!(op, "get" | "getp") {
                        obj.readers.insert(f.clone());
                        writer = s
                            .stores
                            .get(&(i, off))
                            .filter(|(width, _)| *width == n)
                            .map(|(_, event)| *event);
                        if writer.is_some() {
                            s.read_after_write += 1
                        }
                    } else {
                        obj.writers.insert(f.clone());

                        if op == "put" && off == obj.next_byte {
                            obj.contiguous_writes += 1;
                            obj.next_byte = off + n;
                        }
                        timeline.write(index, (i, off), n, if op == "putp" { y } else { None });
                        s.write(i, off, n, index);
                        if op == "putp" {
                            let owner = s.objects[i].kind.clone();
                            if let Some((j, _)) = y {
                                let other = &mut s.objects[j];
                                other.aliases.insert(label(x));
                                if owner != "stack" {
                                    other.retained.insert(label(x));
                                }
                                if owner == "static" && other.kind == "heap" {
                                    s.static_retention += 1;
                                }
                                if owner == "heap" && other.kind == "heap" {
                                    s.link(i, off, j);
                                }
                            }
                        }
                    }
                } else {
                    s.unmapped += 1
                }
            }
            "compare" => {
                y = s.find(b);
                value = Some(n);
                if let (Some((i, _)), Some((j, _))) = (x, y) {
                    if s.objects[i].kind == "heap" && s.objects[j].kind == "heap" {
                        s.identity += 1;
                        s.objects[i].comparisons += 1;
                    }
                }
            }
            "offset" => y = s.find(b),
            "pass" | "arg" => {
                value = Some(b);
                if let Some((i, _)) = x {
                    s.objects[i].passed_to.insert(if op == "arg" {
                        f.clone()
                    } else {
                        info[4].clone()
                    });
                }
            }
            "ret" | "retp" => {
                if op == "ret" {
                    x = None;
                    value = Some(a)
                } else if let Some((i, _)) = x {
                    s.objects[i].returns.insert(f.clone());
                }
                for addr in s.frames.pop().context("unbalanced return")? {
                    s.close(addr, index, "frame")
                }
            }
            "branch" => {
                x = None;
                value = Some(a)
            }
            _ => {
                x = None;
            }
        }
        let mut j = json!({"i":index,"site":key,"op":op,"fn":f,"line":info[1],"file":info[0]});
        if x.is_some() {
            j["x"] = label(x).into()
        }
        if y.is_some() {
            j["y"] = label(y).into()
        }
        if matches!(op, "putp" | "getp") {
            j["referent"] = if b == 0 {
                "null".into()
            } else if y.is_some() {
                label(y).into()
            } else {
                "unmapped".into()
            };
        }
        if let Some(v) = value {
            j["value"] = v.into()
        }
        if let Some(v) = writer {
            j["definition"] = v.into()
        }
        if previous.is_some() {
            j["previous"] = label(previous).into()
        }
        if op == "realloc" {
            j["success"] = (a != 0).into()
        }
        if matches!(op, "get" | "put" | "getp" | "putp" | "copy" | "fill") {
            j["bytes"] = n.into()
        }
        if matches!(op, "pass" | "compare") {
            j["detail"] = info[4].clone().into()
        }
        serde_json::to_writer(&mut out, &j)?;
        out.write_all(b"\n")?;
    }
    out.flush()?;
    ensure!(
        s.frames.is_empty() && count != 0,
        "missing returns or no events in selected scope"
    );
    let mut report = s.infer();
    let relations = timeline.finish(|id| s.objects[id].released);
    report["observed_edges"] = relations.len().into();
    save(&dest.join("relations.json"), &relations)?;
    save(&dest.join("objects.json"), &s.objects)?;
    report["events"] = count.into();
    report["dropped"] = lost.into();
    report["sites_reached"] = hits.len().into();
    report["sites_total"] = sites.len().into();
    report["bytes"] = bytes.len().into();
    Ok(report)
}

pub struct TraceRequest<'a> {
    pub specs: &'a [Command],
    pub cfg: &'a Config,
    pub root: &'a Path,
    pub stage: &'a Path,
    pub tmp: &'a Path,
    pub reference: &'a Path,
}
impl TraceRequest<'_> {
    pub fn collect(self, g: &Graph<'_>) -> Result<Vec<Value>> {
        let Self {
            specs,
            cfg,
            root,
            stage,
            tmp,
            reference,
        } = self;
        let native = std::env::var_os("PORTC_NATIVE")
            .map(PathBuf::from)
            .unwrap_or_else(|| Path::new(env!("CARGO_MANIFEST_DIR")).join("../../native/build"));
        let tool = native
            .join("portc-probes")
            .canonicalize()
            .context("run bash native/build.sh and set PORTC_NATIVE to its build directory")?;
        let rt = native.join("runtime.o").canonicalize()?;
        let trace = stage.join("trace");
        fs::create_dir(&trace)?;
        let mut selected = Set::new();
        let mut q = vec![];
        for name in &cfg.roots {
            let before = q.len();
            q.extend(
                g.funcs
                    .iter()
                    .enumerate()
                    .filter_map(|(i, (_, f))| (f.name == *name).then_some(i)),
            );
            ensure!(q.len() > before, "unknown trace root {name}");
        }
        while let Some(i) = q.pop() {
            if selected.insert(i) {
                q.extend(g.deps[i].iter().copied());
            }
        }
        let mut sites = Map::new();
        let mut obj = vec![];
        for (i, c) in specs.iter().enumerate() {
            let bare = tmp.join("source.ll");
            let ir = tmp.join("probed.ll");
            let log = tmp.join("sites");
            let output = tmp.join(format!("traced{i}.o"));
            let functions = selected
                .iter()
                .filter_map(|&j| (g.funcs[j].0 == i).then_some(g.funcs[j].1.name.clone()))
                .collect::<Vec<_>>();
            if !selected.is_empty() && functions.is_empty() {
                obj.push(tmp.join(format!("unit{i}.o")));
                continue;
            }
            command(
                &c.args(
                    "clang",
                    &["-O0", "-g", "-S", "-emit-llvm", "-o", &text(&bare)?],
                )?,
                &c.dir,
                tmp,
            )?;
            let mut args = vec![
                text(&tool)?,
                text(&bare)?,
                text(&ir)?,
                text(&log)?,
                (i + 1).to_string(),
                if cfg.thin {
                    "thin".to_owned()
                } else {
                    "full".to_owned()
                },
            ];
            args.extend(functions);
            command(&args, tmp, tmp)?;
            for row in fs::read_to_string(&log)?.lines() {
                let mut cols = row.split('\t');
                let key = cols.next().unwrap().parse::<u64>()?;
                let data = cols.map(str::to_owned).collect::<Vec<_>>();
                ensure!(
                    data.len() == 5 && sites.insert(key, data).is_none(),
                    "invalid site table"
                );
            }
            command(
                &[
                    "clang".into(),
                    "-c".into(),
                    text(&ir)?,
                    "-o".into(),
                    text(&output)?,
                ],
                tmp,
                tmp,
            )?;
            obj.push(output);
        }
        save(&trace.join("sites.json"), &sites)?;
        obj.push(rt);
        let target = tmp.join("observed");
        build::link(specs, root, cfg, &obj, &target, tmp)?;
        let mut fail_cfg = cfg.clone();
        let fault_target = tmp.join("fault-traced");
        let fault_reference = tmp.join("fault-baseline");
        if !cfg.deny_allocations.is_empty() {
            ensure!(
                cfg.deny_allocations.iter().all(|n| *n > 0)
                    && !cfg.link.iter().any(|s| s.contains("--wrap=")),
                "positive fault ordinals without existing link wrappers required"
            );
            let faults = native.join("faults.o").canonicalize()?;
            let mut original: Vec<_> = (0..specs.len())
                .map(|k| tmp.join(format!("unit{k}.o")))
                .collect();
            original.push(faults.clone());
            obj.push(faults);
            for sym in ["malloc", "calloc", "realloc"] {
                fail_cfg.link.push(format!("-Wl,--wrap={sym}"));
            }
            build::link(specs, root, &fail_cfg, &original, &fault_reference, tmp)?;
            build::link(specs, root, &fail_cfg, &obj, &fault_target, tmp)?;
        }
        let mut runs = cfg.workloads.clone();
        if runs.is_empty() {
            runs.push(String::new());
            if g.funcs
                .iter()
                .any(|(_, f)| f.calls.iter().any(|x| x == "scanf"))
            {
                for n in [1, 2, 3, 7, 16] {
                    runs.push((0..n).map(|j| format!("{j} ")).collect::<String>() + "\n");
                }
            }
        }
        ensure!(
            runs.len().saturating_mul(cfg.deny_allocations.len() + 1) <= 64,
            "at most 64 workloads per trace"
        );
        let mut reports = vec![];
        let workloads = runs.iter().flat_map(|stdin| {
            std::iter::once(0)
                .chain(cfg.deny_allocations.iter().copied())
                .map(move |ordinal| (stdin, ordinal))
        });
        for (i, (stdin, ordinal)) in workloads.enumerate() {
            let d = trace.join(i.to_string());
            fs::create_dir(&d)?;
            let stream = tmp.join(format!("{i}.trace"));
            let data = stdin.as_bytes();
            let (before, after) = if ordinal == 0 {
                (reference, target.as_path())
            } else {
                (fault_reference.as_path(), fault_target.as_path())
            };
            let hit = tmp.join(format!("hit-{i}"));
            let mut env = vec![];
            if ordinal > 0 {
                env.push(("PORTC_FAIL_AT", ordinal.to_string()));
                env.push(("PORTC_FAIL_RESULT", text(&hit)?));
            }
            let a = execute(before, tmp, data, &env)?;
            let replay = execute(before, tmp, data, &env)?;
            ensure!(a.same(&replay), "unstable reference at run {i}");
            let fault = if ordinal > 0 {
                let v = fs::read_to_string(&hit)?;
                ensure!(v.starts_with("1 "), "allocation {ordinal} not reached");
                fs::write(&hit, b"")?;
                Some(v)
            } else {
                None
            };
            env.push(("PORTC_STREAM", text(&stream)?));
            let b = execute(after, tmp, data, &env)?;
            if let Some(v) = fault {
                ensure!(
                    fs::read_to_string(&hit)? == v,
                    "instrumentation changed allocation count"
                );
            }
            ensure!(
                a.same(&b),
                "instrumentation changed status, stdout, stderr or working files on run {i}"
            );
            fs::write(d.join("stdin"), data)?;
            fs::write(d.join("stdout"), &a.stdout)?;
            fs::write(d.join("stderr"), &a.stderr)?;
            let mut report = decode(&fs::read(stream)?, &sites, &d)?;
            report["input"] = hash(data).into();
            report["status"] = a.status.into();
            report["files"] = serde_json::to_value(&a.files)?;
            report["neutral"] = true.into();
            report["denied_ordinal"] = (ordinal > 0).then_some(ordinal).into();
            report["reference_replayed"] = true.into();
            report["thin"] = cfg.thin.into();
            report["native_us"] = (a.micros as u64).into();
            report["traced_us"] = (b.micros as u64).into();
            reports.push(report);
        }
        Ok(reports)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn new_epoch_at_same_address() {
        let mut s = State::default();
        s.start(84, 8, "heap", 1, "get").unwrap();
        assert_eq!(s.find(86), Some((0, 2)));
        assert!(s.find(92).is_none());
        s.close(84, 2, "resize");
        s.start(84, 12, "heap", 2, "grow").unwrap();
        assert_eq!(s.find(86), Some((1, 2)));
        assert_eq!(s.objects[1].prior_at_address, Some(0));
    }
    #[test]
    fn partial_store_revokes_whole_definition() {
        let mut s = State::default();
        s.write(0, 0, 8, 1);
        s.edges.insert((0, 0), 2);
        s.write(0, 8, 8, 2);
        s.write(0, 4, 2, 3);
        assert!(!s.stores.contains_key(&(0, 0)));
        assert!(s.edges.is_empty());
        assert_eq!(s.stores[&(0, 8)], (8, 2));
    }
    #[test]
    fn lost_trace_refused() {
        let mut b = [0; 16];
        b[8] = 1;
        assert!(decode(&b, &Map::new(), Path::new(".")).is_err());
    }
}
