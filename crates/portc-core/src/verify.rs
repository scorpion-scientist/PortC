//! Independent typed input generation and comparison at private function boundaries.
use crate::{emit, graph::Graph, hash, model::*, process::*};
use anyhow::{ensure, Context, Result};
use std::{
    collections::BTreeSet,
    fs,
    path::{Path, PathBuf},
};

fn conversion(ty: &str, v: &str) -> (String, String) {
    match ty {
        "f32" | "f64" => (
            format!("((double)(int)({v}%2001)-1000.0)/8.0"),
            format!("((({v}%2001) as {ty})-1000.0)/8.0"),
        ),
        "bool" => (format!("(({v})!=0)"), format!("({v}!=0)")),
        _ => (v.into(), format!("({v} as {ty})")),
    }
}
fn observe(t: &str, n: &str, c: &mut String, r: &mut String) {
    let (cx, rx) = match t {
        "f32" => (format!("pc_f32({n})"), format!("{n}.to_bits() as u64")),
        "f64" => (format!("pc_f64({n})"), format!("{n}.to_bits()")),
        _ => (format!("(unsigned long long)({n})"), format!("{n} as u64")),
    };
    *c += &format!("printf(\" %016llx\", (unsigned long long)({cx}));\n");
    *r += &format!("print!(\" {{:016x}}\",{rx});\n");
}
fn inputs(l: &Lowering) -> Vec<u64> {
    let mut v = vec![
        0,
        1,
        2,
        3,
        4,
        7,
        8,
        15,
        16,
        31,
        32,
        63,
        64,
        127,
        128,
        255,
        256,
        1023,
        65535,
        65536,
        u64::MAX,
        u64::MAX - 1,
        0x80000000,
        0x7fffffff,
        0xffffffff,
        1 << 63,
    ];
    for &x in l.literals.iter().take(24) {
        v.extend([x.wrapping_sub(1), x, x.wrapping_add(1)])
    }
    for j in 0..32 {
        v.push((j * 37 + 9) % 101)
    }
    v
}
fn boundary(g: &Graph<'_>, i: usize) -> (String, String, usize) {
    let f = g.funcs[i].1;
    let l = f.lowering.as_ref().unwrap();
    let tag = &g.tags[i];
    if let Some(r) = &f.region {
        return crate::memory::observe::boundary(r, &f.name, tag);
    }
    let seed = inputs(l);
    let n = seed.len();
    let rounds = if l.params.is_empty() { 1 } else { n * 2 };
    let mut c=format!("{{const unsigned long long pc_values[]={{ {} }};for(unsigned pc_i=0;pc_i<{rounds};pc_i++) {{\n",seed.iter().map(|v|format!("{v}ULL")).collect::<Vec<_>>().join(","));
    let mut r = format!("{{let pc_values:[u64;{n}]={seed:?};for pc_i in 0..{rounds}usize {{\n");
    let mut ca = vec![];
    let mut ra = vec![];
    let mut co = String::new();
    let mut ro = String::new();
    for (j, p) in l.params.iter().enumerate() {
        let var = format!("pc_p{j}");
        let sample =
            |d: usize| format!("pc_values[(pc_i+{}+(pc_i/{n})*{})%{n}]", d * 5, 13 * d + 1);
        let (cv, rv) = conversion(&p.rust, &sample(j));
        let typ =
            p.c.trim_end_matches(" restrict")
                .trim_end_matches('*')
                .trim()
                .trim_start_matches("const ");
        match &p.kind {
            Kind::Value => {
                if l.owned_length == Some(j) {
                    c += &format!("{typ} {var}=1+pc_i%64;\n");
                    r += &format!("let {var}=1+(pc_i%64) as u32;\n");
                } else if l
                    .params
                    .iter()
                    .any(|x| matches!(x.kind,Kind::Slice{count,..} if count==j))
                {
                    c += &format!("{typ} {var}=pc_i%17;\n");
                    r += &format!("let {var}=(pc_i%17) as {};\n", p.rust)
                } else {
                    let v = if p.rust.starts_with('i') {
                        format!("(long long)({cv})%129")
                    } else {
                        cv
                    };
                    let w = if p.rust.starts_with('i') {
                        format!("(({} as i64)%129) as {}", sample(j), p.rust)
                    } else {
                        rv
                    };
                    c += &format!("{typ} {var}=({typ})({v});\n");
                    r += &format!("let {var}={w};\n");
                }
                ca.push(var.clone());
                ra.push(var)
            }
            Kind::Cell { mutable } => {
                c += &format!("{typ} {var}=({typ})({cv});\n");
                r += &format!("let mut {var}={rv};\n");
                ca.push(format!("&{var}"));
                ra.push(format!("&{}{var}", if *mutable { "mut " } else { "" }));
                observe(&p.rust, &var, &mut co, &mut ro);
            }
            Kind::View {
                fields, mutable, ..
            } => {
                c += &format!("{typ} {var}={{0}};\n");
                r += &format!("let mut {var}=Record_{tag}{{");
                for (k, (field, t)) in fields.iter().enumerate() {
                    let (cv, rv) = conversion(t, &sample(k + j));
                    c += &format!("{var}.{field}={cv};\n");
                    r += &format!("v_{field}:{rv},");
                    let mut rs = String::new();
                    observe(t, &format!("{var}.{field}"), &mut co, &mut rs);
                    ro += &rs.replace(&format!("{var}.{field}"), &format!("{var}.v_{field}"));
                }
                r += "};\n";
                ca.push(format!("&{var}"));
                ra.push(format!("&{}{var}", if *mutable { "mut " } else { "" }));
            }
            Kind::Slice { mutable, .. } => {
                ensure_scalar(&p.rust);
                let sample = format!("pc_values[(pc_i+pc_j+{})%{n}]", j * 5);
                let (cv, rv) = conversion(&p.rust, &sample);
                c+=&format!("{typ} {var}[17];for(unsigned pc_j=0;pc_j<17;pc_j++) {var}[pc_j]=({typ})({cv});\n");
                r += &format!(
                    "let mut {var}:[{};17]=std::array::from_fn(|pc_j|{rv});\n",
                    p.rust
                );
                ca.push(var.clone());
                ra.push(format!("&{}{var}", if *mutable { "mut " } else { "" }));
                co += "for(unsigned pc_j=0;pc_j<17;pc_j++){";
                ro += "for pc_j in 0..17{";
                observe(&p.rust, &format!("{var}[pc_j]"), &mut co, &mut ro);
                co += "}\n";
                ro += "}\n";
            }
        }
    }
    let cc = format!("{}({})", f.name, ca.join(","));
    let rr = format!("{tag}({})", ra.join(","));
    c += &format!("printf(\"{tag} %u\",pc_i);");
    r += &format!("print!(\"{tag} {{}}\",pc_i);");
    if !l.returns_void {
        c += &format!("__auto_type pc_result={cc};");
        r += &format!("let pc_result={rr};");
        observe(&l.result, "pc_result", &mut c, &mut r);
    } else {
        c += &format!("{cc};");
        r += &format!("{rr};")
    }
    c += &co;
    c += "puts(\"\");}}\n";
    r += &ro;
    r += "println!();}}\n";
    (c, r, rounds)
}
fn ensure_scalar(t: &str) {
    debug_assert!(matches!(
        t,
        "i8" | "i16" | "i32" | "i64" | "u8" | "u16" | "u32" | "u64" | "f32" | "f64" | "bool"
    ))
}
pub struct Batch<'a> {
    pub tmp: &'a Path,
    pub stage: &'a Path,
    pub old: Option<&'a Path>,
    pub specs: &'a [Command],
    pub units: &'a [Unit],
    pub cfg: &'a Config,
    pub root: &'a Path,
    pub tools: &'a str,
}
pub struct Verified {
    pub index: usize,
    pub evidence: Evidence,
}
fn closure(g: &Graph<'_>, ids: &[usize]) -> BTreeSet<usize> {
    let mut jobs = ids.to_vec();
    let mut seen = BTreeSet::new();
    while let Some(i) = jobs.pop() {
        if seen.insert(i) {
            jobs.extend(g.deps[i].iter().copied());
        }
    }
    seen
}
pub type Outcome = (Vec<usize>, Result<Vec<Verified>>);
impl Batch<'_> {
    // A single trapping function should not hide unrelated results in the same TU.
    pub fn isolate(&self, g: &Graph<'_>, u: usize, ids: &[usize]) -> Vec<Outcome> {
        let result = self.check(g, u, ids);
        if result.is_ok() || ids.len() == 1 {
            return vec![(ids.to_vec(), result)];
        }
        let (a, b) = ids.split_at(ids.len() / 2);
        let mut rows = self.isolate(g, u, a);
        rows.extend(self.isolate(g, u, b));
        rows
    }
    pub fn check(&self, g: &Graph<'_>, u: usize, ids: &[usize]) -> Result<Vec<Verified>> {
        let work = Scratch::new(self.tmp)?;
        let dir = &work.0;
        let spec = &self.specs[u];
        let mut c=format!("#define main pc_original_main\n#include {:?}\n#undef main\n#include <stdio.h>\n#include <string.h>\nstatic unsigned pc_f32(float x){{unsigned z;memcpy(&z,&x,4);return z;}}\nstatic unsigned long long pc_f64(double x){{unsigned long long z;memcpy(&z,&x,8);return z;}}\nint main(void){{\n",text(&spec.file)?);
        let mut r = String::from(
            "#![allow(unused_mut,unused_parens)]\nuse reconstructed::*;\nfn main(){\n",
        );
        let mut counts = vec![];
        for &i in ids {
            let (cc, rr, count) = boundary(g, i);
            c += &cc;
            r += &rr;
            counts.push(count)
        }
        c += "return 0;}\n";
        r += "}\n";
        let reachable = closure(g, ids);
        let sources: BTreeSet<_> = reachable.iter().map(|i| g.funcs[*i].0).collect();
        let keys: Vec<_> = sources.iter().map(|&j| &self.units[j].key).collect();
        let code: Vec<_> = reachable.iter().map(|&j| emit::item(g, j)).collect();
        let key = hash(&serde_json::to_vec(&(
            self.tools,
            SCHEMA,
            &self.cfg.link,
            keys,
            code,
            &c,
            &r,
        ))?);
        let relative = format!("checks/{key}");
        let target = self.stage.join(&relative);
        fs::create_dir_all(&target)?;
        fs::write(target.join("oracle.c"), &c)?;
        fs::write(target.join("probe.rs"), &r)?;
        let previous = self.old.map(|d| d.join(&relative));
        let reusable = previous
            .as_ref()
            .is_some_and(|d| d.join("complete").is_file())
            && self.cfg.link.is_empty();
        let (before, after) = if reusable {
            let old = previous.unwrap();
            let pair = (
                fs::read(old.join("expected"))?,
                fs::read(old.join("actual"))?,
            );
            fs::copy(old.join("metrics.json"), target.join("metrics.json"))?;
            pair
        } else {
            let driver = target.join("oracle.c");
            let mut objs: Vec<PathBuf> = vec![];
            let mut checked_objs = vec![];
            for j in sources {
                let s = &self.specs[j];
                let o = dir.join(format!("{j}.o"));
                let input = if j == u { &driver } else { &s.file };
                let mut args = vec![s.compiler.clone()];
                args.extend(s.flags.clone());
                if u != j {
                    args.push(format!("-Dmain=pc_other_{j}"))
                }
                args.extend([
                    "-Wno-error".into(),
                    "-ffunction-sections".into(),
                    "-fdata-sections".into(),
                    "-c".into(),
                    text(input)?,
                    "-o".into(),
                    text(&o)?,
                ]);
                command(&args, &s.dir, dir)?;
                objs.push(o);
                if j != u {
                    args[0] = "clang".into();
                    let second = dir.join(format!("{j}.checked.o"));
                    *args.last_mut().unwrap() = text(&second)?;
                    args.extend([
                        "-fsanitize=undefined".into(),
                        "-fsanitize-trap=undefined".into(),
                    ]);
                    command(&args, &s.dir, dir)?;
                    checked_objs.push(second);
                }
            }
            let bin = dir.join("reference");
            let mut args = vec![spec.compiler.clone(), "-Wl,--gc-sections".into()];
            for o in &objs {
                args.push(text(o)?)
            }
            args.extend(self.cfg.link.clone());
            args.extend(["-o".into(), text(&bin)?]);
            command(&args, self.root, dir)?;
            let rb = dir.join("rust");
            command(
                &[
                    "rustc".into(),
                    "--edition=2021".into(),
                    text(&target.join("probe.rs"))?,
                    "--extern".into(),
                    format!(
                        "reconstructed={}",
                        text(&self.tmp.join("libreconstructed.rlib"))?
                    ),
                    "-C".into(),
                    "strip=symbols".into(),
                    "-o".into(),
                    text(&rb)?,
                ],
                dir,
                dir,
            )?;
            let a = execute(&bin, dir, &[], &[])?;
            let b = execute(&rb, dir, &[], &[])?;
            fs::write(
                target.join("metrics.json"),
                serde_json::to_vec(
                    &serde_json::json!({"c_us":a.micros,"rust_us":b.micros,"c_status":a.status,"rust_status":b.status,"stderr_c":a.stderr,"stderr_rust":b.stderr}),
                )?,
            )?;
            ensure!(
                a.status == 0
                    && b.status == 0
                    && a.stderr.is_empty()
                    && b.stderr.is_empty()
                    && a.files.is_empty()
                    && b.files.is_empty(),
                "nonzero status or diagnostic during comparison"
            );
            // Second oracle catches exercised undefined arithmetic, invalid shifts and misaligned access.
            let checked = dir.join("checked");
            let mut args = vec!["clang".to_string()];
            args.extend(spec.flags.clone());
            args.extend([
                "-Wno-error".into(),
                "-ffunction-sections".into(),
                "-fdata-sections".into(),
                "-Wl,--gc-sections".into(),
                "-fsanitize=undefined".into(),
                "-fsanitize-trap=undefined".into(),
                text(&driver)?,
            ]);
            for o in &checked_objs {
                args.push(text(o)?);
            }
            args.extend(self.cfg.link.clone());
            args.extend(["-o".into(), text(&checked)?]);
            command(&args, &spec.dir, dir)?;
            let sanity = execute(&checked, dir, &[], &[])
                .context("UB trap or failed checked C execution")?;
            ensure!(
                a.same(&sanity),
                "checked C disagrees with native C, undefined behavior or configuration mismatch"
            );
            (a.stdout, b.stdout)
        };
        fs::write(target.join("expected"), &before)?;
        fs::write(target.join("actual"), &after)?;
        let cs = std::str::from_utf8(&before)?.lines().collect::<Vec<_>>();
        let rs = std::str::from_utf8(&after)?.lines().collect::<Vec<_>>();
        ensure!(
            cs.len() == counts.iter().sum::<usize>() && rs.len() == cs.len(),
            "missing or extra output"
        );
        let mut at = 0;
        let mut results = vec![];
        for (&i, n) in ids.iter().zip(counts) {
            let x = &cs[at..at + n];
            let y = &rs[at..at + n];
            at += n;
            for (j, z) in x.iter().enumerate() {
                ensure!(
                    z.starts_with(&format!("{} {j} ", g.tags[i])),
                    "missing C observation"
                );
            }
            let first_difference = x
                .iter()
                .zip(y)
                .find(|(a, b)| a != b)
                .map(|(a, b)| format!("C {a}, Rust {b}"));
            results.push(Verified {
                index: i,
                evidence: Evidence {
                    cases: n,
                    digest_c: hash(x.join("\n").as_bytes()),
                    digest_rust: hash(y.join("\n").as_bytes()),
                    first_difference,
                    test: relative.clone(),
                    reused: reusable,
                },
            });
        }
        fs::write(target.join("complete"), &key)?;
        Ok(results)
    }
}

impl Batch<'_> {
    /// Compare linked executables as processes. No harness replacement of C main.
    pub fn program(&self) -> Result<Evidence> {
        let dir = self.stage.join("process");
        fs::create_dir(&dir)?;
        let mut objects = Vec::new();
        for (index, s) in self.specs.iter().enumerate() {
            let out = self.tmp.join(format!("sanity{index}.o"));
            let args = s.args(
                "clang",
                &[
                    "-fsanitize=undefined",
                    "-fsanitize-trap=undefined",
                    "-c",
                    "-o",
                    &text(&out)?,
                ],
            )?;
            command(&args, &s.dir, self.tmp)?;
            objects.push(out);
        }
        let checked = self.tmp.join("checked-program");
        crate::build::link(
            self.specs, self.root, self.cfg, &objects, &checked, self.tmp,
        )?;
        let observe = |file: &Path| execute(file, self.tmp, &[], &[]);
        let original = self.tmp.join("baseline");
        let native = observe(&original)?;
        ensure!(
            native.same(&observe(&original)?),
            "nondeterministic original process"
        );
        ensure!(
            native.same(&observe(&checked)?),
            "checked build disagrees with C reference"
        );
        let rust = observe(&self.tmp.join("program"))?;
        let store = |name: &str, obs: &Observation| -> Result<String> {
            let data = serde_json::to_vec(
                &serde_json::json!({"status":obs.status,"files":obs.files,"stdout":obs.stdout,"stderr":obs.stderr}),
            )?;
            fs::write(dir.join(name), &data)?;
            Ok(hash(&data))
        };
        Ok(Evidence {
            cases: 1,
            digest_c: store("native.json", &native)?,
            digest_rust: store("rust.json", &rust)?,
            first_difference: (!native.same(&rust)).then(|| {
                format!(
                    "exit {} vs {}, compare process/native.json with process/rust.json",
                    native.status, rust.status
                )
            }),
            test: "process".into(),
            reused: false,
        })
    }
}
