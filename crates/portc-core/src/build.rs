use crate::{hash, model::*, process::*};
use anyhow::{bail, ensure, Context, Result};
use serde::Deserialize;
use std::{
    collections::BTreeMap,
    fs,
    path::{Path, PathBuf},
};

#[derive(Deserialize)]
struct Db {
    directory: PathBuf,
    file: PathBuf,
    arguments: Option<Vec<String>>,
    command: Option<String>,
}
fn driver(c: &str) -> Result<String> {
    let base = c.rsplit('/').next().unwrap();
    ensure!(
        ["clang", "gcc", "cc"].iter().any(|p| base == *p
            || base
                .strip_prefix(&format!("{p}-"))
                .is_some_and(|s| !s.is_empty() && s.chars().all(|ch| ch.is_ascii_digit()))),
        "unsupported compiler {c}"
    );
    Ok(c.to_string())
}
// Retain only arguments with explicit semantics. Do not replay arbitrary build commands.
fn clean(args: &[String], dir: &Path, file: &Path) -> Result<Vec<String>> {
    let mut i = args.iter();
    let mut out = vec![];
    while let Some(a) = i.next() {
        match a.as_str(){
   "-c"|"-MD"|"-MMD"|"-MP"|"-g"|"-g0"|"-g1"|"-g2"|"-g3"|"-gline-tables-only"=>continue,
   "-o"|"-MF"|"-MT"|"-MQ"=>{i.next().context("missing build output argument")?;continue},
   "-I"|"-D"|"-U"|"-isystem"|"-include"|"-iquote"|"-idirafter"|"-isysroot"=>{out.push(a.clone());out.push(i.next().context("missing option value")?.clone());continue},
   "-pthread"|"-pedantic"|"-pedantic-errors"|"-ansi"|"-w"|"-pipe"|"-m64"|"-ffp-contract=off"|"-fno-builtin"|"-fno-strict-aliasing"|"-fno-omit-frame-pointer"|"-ffunction-sections"|"-fdata-sections"|"-fPIC"|"-fpic"|"-fPIE"|"-fpie"|"-fcommon"|"-fno-common"|"-fwrapv"|"-fno-stack-protector"=>{},
   _ if ["-I","-U","-D","-std=","-isystem","-iquote","-fvisibility="].iter().any(|p|a.starts_with(p)) || a.starts_with("-W")&&!a.contains(',')=>{},
   _ if ["-O0","-O1","-O2","-O3","-Os","-Og","-Oz"].contains(&a.as_str())=>{},
   _ if !a.starts_with('-') && dir.join(a).canonicalize().as_deref().ok()==Some(file)=>continue,
   _ =>bail!("unsupported compiler argument {a:?}; provide one reviewed configuration per source"),
  }
        out.push(a.clone())
    }
    Ok(out)
}
fn collect(root: &Path, file: &Path, items: &mut Vec<PathBuf>) -> Result<()> {
    for e in fs::read_dir(file)? {
        let e = e?;
        let p = e.path();
        let ty = e.file_type()?;
        if ty.is_symlink() {
            continue;
        }
        if ty.is_dir()
            && !p.join(".portc-store").exists()
            && !matches!(
                e.file_name().to_str(),
                Some(".git" | "target" | "build" | ".portc")
            )
        {
            collect(root, &p, items)?
        } else if ty.is_file() && p.extension().is_some_and(|s| s == "c") {
            items.push(p.strip_prefix(root)?.to_owned());
        }
    }
    Ok(())
}
pub fn discover(input: &Path) -> Result<(PathBuf, Config, Vec<Command>)> {
    let input = input.canonicalize()?;
    let only = input.is_file();
    let root = if only {
        input.parent().unwrap().to_owned()
    } else {
        input.clone()
    };
    let cfg = root.join("portc.json");
    let conf: Config = if !only && cfg.is_file() {
        serde_json::from_slice(&fs::read(&cfg)?).context("invalid portc.json")?
    } else {
        Config::default()
    };
    for arg in &conf.link {
        ensure!(
            arg == "-pthread"
                || arg.starts_with("-l")
                || arg.starts_with("-L")
                || arg.starts_with("-Wl,--wrap=")
                || arg.ends_with(".a") && !arg.starts_with('-'),
            "unrecognized link argument {arg}"
        )
    }
    let mut units = BTreeMap::new();
    let db = root.join(conf.database.as_deref().unwrap_or("compile_commands.json"));
    if !only && (conf.database.is_some() || db.exists() && conf.sources.is_empty()) {
        ensure!(conf.sources.is_empty(), "choose either database or sources");
        let db = db.canonicalize()?;
        for row in serde_json::from_slice::<Vec<Db>>(&fs::read(&db)?)? {
            let dir = db.parent().unwrap().join(row.directory).canonicalize()?;
            let file = dir.join(row.file).canonicalize()?;
            if file.extension().is_none_or(|x| x != "c") {
                bail!("non-C translation unit {}", file.display())
            }
            let a = row
                .arguments
                .or_else(|| shlex::split(&row.command.unwrap_or_default()))
                .context("cannot split compiler command")?;
            let compiler = driver(
                conf.compiler
                    .as_ref()
                    .or(a.first())
                    .context("empty command")?,
            )?;
            let mut flags = clean(a.get(1..).context("empty command")?, &dir, &file)?;
            flags.extend(clean(&conf.flags, &dir, &file)?);
            let unit = Command {
                file: file.clone(),
                dir,
                compiler,
                flags,
            };
            if let Some(old) = units.insert(file, unit.clone()) {
                ensure!(
                    old.dir == unit.dir && old.flags == unit.flags && old.compiler == unit.compiler,
                    "conflicting variants of {}; select one target",
                    unit.file.display()
                )
            }
        }
    } else {
        let mut files = vec![];
        if only {
            files.push(input)
        } else if conf.sources.is_empty() {
            collect(&root, &root, &mut files)?
        } else {
            files = conf.sources.iter().map(PathBuf::from).collect()
        }
        for f in files {
            let file = root.join(f).canonicalize()?;
            ensure!(
                file.is_file() && file.extension().is_some_and(|s| s == "c"),
                "expected an existing .c file"
            );
            let mut flags = clean(&conf.flags, &root, &file)?;
            if !flags.iter().any(|x| x.starts_with("-std=")) {
                flags.insert(0, "-std=c11".into())
            }
            let compiler = driver(conf.compiler.as_deref().unwrap_or("clang"))?;
            units.insert(
                file.clone(),
                Command {
                    dir: root.clone(),
                    file,
                    compiler,
                    flags,
                },
            );
        }
    }
    ensure!(!units.is_empty(), "no C translation units");
    Ok((root, conf, units.into_values().collect()))
}
pub fn tools(specs: &[Command], tmp: &Path) -> Result<String> {
    let mut keys = vec!["clang", "rustc", "rustfmt"];
    keys.extend(specs.iter().map(|s| s.compiler.as_str()));
    keys.sort_unstable();
    keys.dedup();
    let mut tools = String::new();
    for k in keys {
        let version = command(&[k.to_string(), "--version".into()], tmp, tmp)?;
        tools.push_str(&String::from_utf8_lossy(&version));
        if k != "rustc" && k != "rustfmt" {
            let target = command(&[k.into(), "-dumpmachine".into()], tmp, tmp)?;
            ensure!(
                target.starts_with(b"x86_64") && String::from_utf8_lossy(&target).contains("linux"),
                "requires x86-64 Linux"
            );
            tools.push_str(&String::from_utf8_lossy(&target));
        }
    }
    Ok(tools)
}
impl Command {
    pub fn args(&self, cc: &str, extra: &[&str]) -> Result<Vec<String>> {
        let mut a = vec![cc.to_owned()];
        a.extend(self.flags.clone());
        a.extend(extra.iter().map(|s| s.to_string()));
        a.push(text(&self.file)?);
        Ok(a)
    }
    pub fn preprocess(&self, tmp: &Path, tools: &str) -> Result<(String, Vec<PathBuf>)> {
        let d = Scratch::new(tmp)?;
        let deps = d.0.join("deps");
        let pp = command(
            &self.args("clang", &["-E", "-dD", "-MD", "-MF", &text(&deps)?])?,
            &self.dir,
            &d.0,
        )?;
        let dependencies = || -> Result<Vec<PathBuf>> {
            let text = fs::read_to_string(&deps)?.replace("\\\n", " ");
            Ok(
                shlex::split(text.split_once(':').context("invalid dependency output")?.1)
                    .context("invalid dependency path")?
                    .into_iter()
                    .map(|s| self.dir.join(s))
                    .collect(),
            )
        };
        let mut includes = dependencies()?;
        let original = if self.compiler == "clang" {
            String::new()
        } else {
            let native = command(
                &self.args(&self.compiler, &["-E", "-dD", "-MD", "-MF", &text(&deps)?])?,
                &self.dir,
                &d.0,
            )?;
            includes.extend(dependencies()?);
            hash(&native)
        };
        includes.sort();
        includes.dedup();
        let key = hash(&serde_json::to_vec(&(
            SCHEMA,
            tools,
            self,
            includes
                .iter()
                .map(|f| fs::read(f).map(|s| hash(&s)))
                .collect::<std::io::Result<Vec<_>>>()?,
            hash(&pp),
            original,
        ))?);
        Ok((key, includes))
    }
    pub fn object(&self, tmp: &Path, out: &Path) -> Result<()> {
        command(
            &self.args(&self.compiler, &["-c", "-o", &text(out)?])?,
            &self.dir,
            tmp,
        )?;
        Ok(())
    }
}
pub fn link(
    specs: &[Command],
    root: &Path,
    cfg: &Config,
    objs: &[PathBuf],
    dest: &Path,
    tmp: &Path,
) -> Result<()> {
    let mut a = vec![specs[0].compiler.clone()];
    a.extend(objs.iter().map(|p| text(p)).collect::<Result<Vec<_>>>()?);
    a.extend(cfg.link.clone());
    a.extend(["-o".into(), text(dest)?]);
    command(&a, root, tmp)?;
    Ok(())
}
