//! Build-aware C inventory, restricted safe Rust generation and reproducible behavioral checks.
mod build;
mod emit;
mod front;
mod graph;
mod lower;
pub mod memory;
pub mod model;
mod points;
mod process;
mod store;
mod trace;
mod verify;
use anyhow::{ensure, Context, Result};
use model::*;
use process::*;
use sha2::{Digest, Sha256};
use std::{
    collections::{BTreeMap, BTreeSet},
    fs,
    path::{Path, PathBuf},
    sync::atomic::{AtomicUsize, Ordering},
    time::{Instant, SystemTime, UNIX_EPOCH},
};
use store::*;

pub fn hash(bytes: &[u8]) -> String {
    format!("{:x}", Sha256::digest(bytes))
}
#[derive(Debug, Clone)]
pub struct Request {
    pub input: PathBuf,
    pub output: PathBuf,
    pub mode: Mode,
    pub workers: usize,
    pub trust: bool,
    pub clean: bool,
    pub quiet: bool,
}
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Mode {
    Analyze,
    Build,
    Translate,
    Verify,
    Trace,
    TraceVerify,
}
pub fn status(path: &Path, rollback: bool) -> Result<Report> {
    ensure!(
        path.join(".portc-store").is_file(),
        "no store at {}",
        path.display()
    );
    let db = Store::open(path)?;
    let mut r = if rollback {
        db.rollback()?
    } else {
        db.current()?.context("empty store")?.1
    };
    check_fresh(&mut r);
    Ok(r)
}
fn parallel<T: Send>(
    jobs: usize,
    w: usize,
    f: impl Fn(usize) -> Result<T> + Sync,
) -> Result<Vec<T>> {
    let next = AtomicUsize::new(0);
    std::thread::scope(|scope| {
        let mut handles = vec![];
        for _ in 0..jobs.min(w) {
            handles.push(scope.spawn(|| {
                let mut items = vec![];
                loop {
                    let i = next.fetch_add(1, Ordering::Relaxed);
                    if i >= jobs {
                        break;
                    }
                    let val = f(i);
                    let failed = val.is_err();
                    items.push((i, val));
                    if failed {
                        break;
                    }
                }
                items
            }));
        }
        let mut all = vec![];
        for h in handles {
            all.extend(
                h.join()
                    .map_err(|_| anyhow::anyhow!("analysis worker panicked"))?,
            );
        }
        all.sort_by_key(|x| x.0);
        all.into_iter().map(|(_, v)| v).collect()
    })
}
pub fn run(req: &Request) -> Result<Report> {
    let start = Instant::now();
    ensure!((1..=16).contains(&req.workers), "workers must be 1..16");
    ensure!(
        req.trust || !matches!(req.mode, Mode::Verify | Mode::Trace | Mode::TraceVerify),
        "executing C requires --trust and a trusted project"
    );
    let say = |s: &str| {
        if !req.quiet {
            eprintln!("[portc] {s}")
        }
    };
    let (root, cfg, specs) = build::discover(&req.input)?;
    let store = Store::open(&req.output)?;
    ensure!(store.root != root, "choose separate output");
    let old = store.current()?;
    let previous = old.as_ref().map(|(_, r)| r.revision.clone());
    let oldpath = old
        .as_ref()
        .map(|(p, _)| p.as_path())
        .filter(|_| !req.clean);
    let rev = hash(
        format!(
            "{:?}-{}-{:?}",
            SystemTime::now().duration_since(UNIX_EPOCH)?,
            std::process::id(),
            previous
        )
        .as_bytes(),
    );
    let stage = Scratch::new(&store.root)?;
    let tmp = Scratch::new(&store.root)?;
    let tmp = &tmp.0;
    let d = &stage.0;
    fs::create_dir(d.join("facts"))?;
    let tools = build::tools(&specs, tmp)?;
    let (mut stats, mut traces) = (
        Stats {
            discovered: specs.len(),
            workers: req.workers,
            ..Stats::default()
        },
        vec![],
    );
    say(&format!(
        "{} translation units, {} workers",
        specs.len(),
        req.workers
    ));
    let t = Instant::now();
    let hits = AtomicUsize::new(0);
    let units = parallel(specs.len(), req.workers, |i| {
        let c = &specs[i];
        let (key, includes) = c
            .preprocess(tmp, &tools)
            .with_context(|| format!("preprocessing {}", c.file.display()))?;
        let logical_path = c.file.strip_prefix(&root).unwrap_or(&c.file);
        let key = hash(&serde_json::to_vec(&(key, logical_path))?);
        let rel = format!("facts/{key}.json");
        let mut u = if let Some(prev) = oldpath.map(|p| p.join(&rel)).filter(|p| p.is_file()) {
            hits.fetch_add(1, Ordering::Relaxed);
            read::<Unit>(&prev)?
        } else {
            front::extract(c, tmp, key.clone(), includes.clone(), logical_path)
                .with_context(|| format!("indexing {}", c.file.display()))?
        };
        ensure!(
            u.key == key && u.file == c.file,
            "unit cache identity mismatch"
        );
        u.includes = includes;
        fs::write(d.join(rel), serde_json::to_vec(&u)?)?;
        Ok(u)
    })?;
    stats.cache_hits = hits.load(Ordering::Relaxed);
    stats.parsed = units.len() - stats.cache_hits;
    stats.analyzed = units.len();
    let mut paths = BTreeSet::new();
    for u in &units {
        paths.insert(u.file.clone());
        paths.extend(u.includes.clone())
    }
    for p in [
        root.join("portc.json"),
        root.join(cfg.database.as_deref().unwrap_or("compile_commands.json")),
    ] {
        if p.is_file() {
            paths.insert(p);
        }
    }
    let files = paths
        .iter()
        .map(|p| {
            Ok((
                p.clone(),
                hash(&fs::read(p).with_context(|| p.display().to_string())?),
            ))
        })
        .collect::<Result<BTreeMap<_, _>>>()?;
    save(
        &d.join("units.json"),
        &units
            .iter()
            .map(|u| (&u.file, &u.key))
            .collect::<BTreeMap<_, _>>(),
    )?;
    let keys: Vec<_> = units.iter().map(|u| &u.key).collect();
    let build = hash(&serde_json::to_vec(&(
        SCHEMA, &cfg, &specs, &keys, &files, &tools,
    ))?);
    let mut g = graph::Graph::link(&units);
    stats.functions = g.funcs.len();
    stats.remaining_c = stats.functions;
    stats.eligible = g.order.len();
    stats.analysis_ms = t.elapsed().as_millis();
    say(&format!(
        "{} functions, {} eligible, {} cached units",
        stats.functions, stats.eligible, stats.cache_hits
    ));
    if req.mode != Mode::Analyze {
        let t = Instant::now();
        let objects = parallel(specs.len(), req.workers, |i| {
            let dest = tmp.join(format!("unit{i}.o"));
            specs[i].object(tmp, &dest)?;
            Ok(dest)
        })?;
        let executable = tmp.join("baseline");
        let has_main = g.funcs.iter().any(|(_, f)| f.name == "main");
        if has_main {
            build::link(&specs, &root, &cfg, &objects, &executable, tmp)?;
        }
        stats.build_ms = t.elapsed().as_millis();
        if matches!(req.mode, Mode::Trace | Mode::TraceVerify) {
            ensure!(has_main, "trace requires main");
            ensure!(
                !memory::concurrent(&g),
                "thread creation requires a thread-safe recorder"
            );
            let t = Instant::now();
            traces = trace::TraceRequest {
                specs: &specs,
                cfg: &cfg,
                root: &root,
                stage: d,
                tmp,
                reference: &executable,
            }
            .collect(&g)?;
            stats.trace_ms = t.elapsed().as_millis();
        }
    }
    if matches!(req.mode, Mode::Translate | Mode::Verify | Mode::TraceVerify) && !g.order.is_empty()
    {
        let t = Instant::now();
        let dest = d.join("candidate");
        emit::package(&g, &dest, tmp, false)?;
        stats.emitted = g.order.len();
        emit::compile(&dest, tmp)?;
        stats.compiled = g.order.len();
        stats.safe_private_bodies = stats.compiled;
        for &i in &g.order {
            g.entries[i].source = Some(format!("candidate/src/lib.rs#{}", g.tags[i]));
            g.entries[i]
                .established
                .push("Rust crate compiled with forbid(unsafe_code)".into());
        }
        stats.translation_ms = t.elapsed().as_millis();
        if matches!(req.mode, Mode::Verify | Mode::TraceVerify) {
            say("verifying typed returns and post-call state against C");
            let t = Instant::now();
            let batch = verify::Batch {
                tmp,
                stage: d,
                old: oldpath,
                specs: &specs,
                units: &units,
                cfg: &cfg,
                root: &root,
                tools: &tools,
            };
            let mut groups = BTreeMap::<usize, Vec<usize>>::new();
            for &i in &g.order {
                if g.funcs[i].1.name != "main" {
                    groups.entry(g.funcs[i].0).or_default().push(i);
                }
            }
            let groups: Vec<_> = groups.into_iter().collect();
            let checked = parallel(groups.len(), req.workers.min(4), |k| {
                let (u, ids) = &groups[k];
                Ok(batch.isolate(&g, *u, ids))
            })?;
            for (ids, checks) in checked.into_iter().flatten() {
                match checks {
                    Err(err) => {
                        for i in ids {
                            let e = &mut g.entries[i];
                            e.decision = Decision::Unresolved;
                            e.reason = format!("oracle did not complete: {err:#}");
                        }
                    }
                    Ok(rows) => {
                        for v in rows {
                            let e = &mut g.entries[v.index];
                            stats.comparisons += v.evidence.cases;
                            if v.evidence.first_difference.is_some() {
                                e.decision = Decision::Rejected;
                                e.reason = "counterexample in ordered comparison".into();
                                stats.mismatches += 1;
                            } else {
                                e.decision = Decision::AcceptedUnderConditions;
                                e.reason="matched observed returns and output state on finite input corpus".into();
                                e.established
                                    .push("native C, checked C and Rust observers agree".into());
                            }
                            e.evidence = Some(v.evidence)
                        }
                    }
                }
            }
            if let Some(&i) = g.order.iter().find(|&&i| g.funcs[i].1.name == "main") {
                let e = &mut g.entries[i];
                match batch.program() {
                    Err(err) => {
                        e.decision = Decision::Unresolved;
                        e.reason = format!("program check failed: {err:#}");
                    }
                    Ok(evidence) => {
                        stats.comparisons += 1;
                        if evidence.first_difference.is_some() {
                            e.decision = Decision::Rejected;
                            e.reason = "program behavior differed".into();
                            stats.mismatches += 1;
                        } else {
                            e.decision = Decision::AcceptedUnderConditions;
                            e.reason = "matched standalone process on empty input".into();
                            e.established.push("C replay, checked build and Rust agreed on exit, streams and working files".into());
                        }
                        e.evidence = Some(evidence);
                    }
                }
            }
            g.propagate();
            for i in 0..g.entries.len() {
                let e = &mut g.entries[i];
                if e.decision == Decision::AcceptedUnderConditions {
                    stats.verified += 1;
                    stats.verified_program |= e.name == "main";
                    stats.verified_from_cache +=
                        usize::from(e.evidence.as_ref().is_some_and(|v| v.reused));
                    e.source = Some(format!("verified/src/lib.rs#{}", g.tags[i]));
                }
            }
            if stats.verified > 0 {
                let approved = d.join("verified");
                emit::package(&g, &approved, tmp, true)?;
                emit::compile(&approved, tmp)?;
            }
            stats.verification_ms = t.elapsed().as_millis();
        }
    }
    memory::publish(d, &g, &units, &traces)?;
    stats.manual = stats.functions - stats.verified;
    let invalidated = old
        .as_ref()
        .filter(|(_, r)| r.build != build)
        .map(|(_, r)| {
            r.decisions
                .iter()
                .filter(|e| e.decision == Decision::AcceptedUnderConditions)
                .map(|e| e.id.clone())
                .collect()
        })
        .unwrap_or_default();
    stats.parent_peak_kib = peak(libc::RUSAGE_SELF);
    stats.max_child_kib = peak(libc::RUSAGE_CHILDREN);
    stats.wall_ms = start.elapsed().as_millis();
    let mut report = Report {
      schema: SCHEMA,
      revision: rev,
      build,
      input: req.input.canonicalize()?,
      stale:false,
      mode: format!("{:?}",req.mode),
      root,config:cfg,commands:specs,toolchain:tools,stats,
      decisions:g.entries,files,previous,invalidated,traces,
 conditions:vec!["Generated Rust uses a separate API. Original files and C ABI remain unchanged.".into(),"Linux x86-64 LP64, single thread, no external observation beyond declared state. Finite checks do not prove equivalence.".into()]};
    ensure!(check_fresh(&mut report), "inputs changed during run");
    store.commit(d, &report)?;
    Ok(report)
}
