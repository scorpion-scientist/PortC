use crate::{hash, model::*, process::Scratch};
use anyhow::{ensure, Context, Result};
use std::{
    collections::BTreeMap,
    fs::{self, File, OpenOptions},
    io::Write,
    os::fd::AsRawFd,
    path::{Path, PathBuf},
};
pub fn save<T: serde::Serialize>(path: &Path, value: &T) -> Result<()> {
    fs::write(path, serde_json::to_vec_pretty(value)?)?;
    Ok(())
}
pub fn read<T: serde::de::DeserializeOwned>(path: &Path) -> Result<T> {
    serde_json::from_slice(&fs::read(path).with_context(|| path.display().to_string())?)
        .with_context(|| path.display().to_string())
}
fn manifest(d: &Path) -> Result<BTreeMap<PathBuf, String>> {
    let mut q = vec![d.to_owned()];
    let mut sums = BTreeMap::new();
    while let Some(folder) = q.pop() {
        for e in fs::read_dir(folder)? {
            let e = e?;
            let p = e.path();
            let ty = e.file_type()?;
            ensure!(!ty.is_symlink(), "symlink in revision");
            if ty.is_dir() {
                q.push(p)
            } else if p != d.join("manifest.json") {
                ensure!(ty.is_file(), "non-file in snapshot");
                sums.insert(p.strip_prefix(d)?.to_owned(), hash(&fs::read(p)?));
            }
        }
    }
    Ok(sums)
}
pub struct Store {
    pub root: PathBuf,
    _lock: File,
}
impl Store {
    pub fn open(path: &Path) -> Result<Self> {
        fs::create_dir_all(path)?;
        let root = path.canonicalize()?;
        let marker = root.join(".portc-store");
        if !marker.exists() {
            ensure!(
                fs::read_dir(&root)?.next().is_none(),
                "output must be empty or a PortC store"
            );
            File::create_new(&marker)?.write_all(b"1\n")?;
        }
        ensure!(fs::read(&marker)? == b"1\n", "invalid store");
        let lock = OpenOptions::new().read(true).write(true).open(&marker)?;
        // SAFETY: the lock file descriptor is owned by Store.
        ensure!(
            unsafe { libc::flock(lock.as_raw_fd(), libc::LOCK_EX | libc::LOCK_NB) } == 0,
            "store is busy"
        );
        fs::create_dir_all(root.join("runs"))?;
        Ok(Self { root, _lock: lock })
    }
    pub fn path(&self, id: &str) -> Result<PathBuf> {
        ensure!(
            id.len() == 64 && id.bytes().all(|x| x.is_ascii_hexdigit()),
            "invalid revision"
        );
        Ok(self.root.join("runs").join(id))
    }
    fn load(&self, id: &str) -> Result<(PathBuf, Report)> {
        let d = self.path(id)?;
        let expected: BTreeMap<PathBuf, String> = read(&d.join("manifest.json"))?;
        ensure!(
            manifest(&d)? == expected,
            "revision {} was edited or damaged; preserving it, use a fresh output",
            id
        );
        let report: Report = read(&d.join("report.json"))?;
        ensure!(
            report.revision == id && report.schema == SCHEMA,
            "unexpected revision or schema"
        );
        Ok((d, report))
    }
    pub fn current(&self) -> Result<Option<(PathBuf, Report)>> {
        let p = self.root.join("CURRENT");
        if !p.exists() {
            return Ok(None);
        }
        self.load(fs::read_to_string(p)?.trim()).map(Some)
    }
    fn select(&self, id: &str) -> Result<()> {
        let d = Scratch::new(&self.root)?;
        let tmp = d.0.join("CURRENT");
        let mut f = File::create(&tmp)?;
        writeln!(f, "{id}")?;
        f.sync_all()?;
        fs::rename(tmp, self.root.join("CURRENT"))?;
        File::open(&self.root)?.sync_all()?;
        Ok(())
    }
    pub fn commit(&self, stage: &Path, report: &Report) -> Result<()> {
        save(&stage.join("report.json"), report)?;
        let m = manifest(stage)?;
        save(&stage.join("manifest.json"), &m)?;
        let mut dirs = vec![stage.to_owned()];
        for key in m
            .keys()
            .chain(std::iter::once(&PathBuf::from("manifest.json")))
        {
            let p = stage.join(key);
            File::open(&p)?.sync_all()?;
            dirs.push(p.parent().unwrap().to_owned());
        }
        dirs.sort();
        dirs.dedup();
        for d in dirs.iter().rev() {
            File::open(d)?.sync_all()?;
        }
        let dest = self.path(&report.revision)?;
        ensure!(!dest.exists(), "revision collision");
        self.current()?;
        fs::rename(stage, dest)?;
        File::open(self.root.join("runs"))?.sync_all()?;
        self.select(&report.revision)
    }
    pub fn rollback(&self) -> Result<Report> {
        let (_, current) = self.current()?.context("no current run")?;
        let id = current.previous.context("no previous revision")?;
        let (_, r) = self.load(&id)?;
        self.select(&id)?;
        Ok(r)
    }
}
pub fn check_fresh(report: &mut Report) -> bool {
    let stale = !matches!(crate::build::discover(&report.input), Ok((_,cfg,commands)) if commands == report.commands && cfg == report.config)
        || report
            .files
            .iter()
            .any(|(p, h)| fs::read(p).map_or(true, |x| hash(&x) != *h));
    report.stale = stale;
    if stale {
        report.stats.verified_from_cache = 0;
        for e in &mut report.decisions {
            if e.decision == Decision::AcceptedUnderConditions {
                e.decision = Decision::Invalidated;
                e.reason = "source or dependency changed; re-run verification".into();
                report.invalidated.push(e.id.clone());
            }
        }
        report.stats.verified = 0;
        report.stats.verified_program = false;
        report.stats.manual = report.stats.functions;
        report.traces.clear();
        report.invalidated.sort();
        report.invalidated.dedup();
    }
    !stale
}
