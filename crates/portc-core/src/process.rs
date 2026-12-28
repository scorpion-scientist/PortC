//! Isolate jobs, never invoke a shell. The compiler and the supplied project must be trusted.
use anyhow::{bail, ensure, Context, Result};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::{
    fs::{self, File},
    os::unix::process::CommandExt,
    path::{Path, PathBuf},
    process::Command,
    thread,
    time::{Duration, Instant},
};
static NEXT: AtomicUsize = AtomicUsize::new(0);
pub(crate) struct Scratch(pub PathBuf);
impl Scratch {
    pub fn new(base: &Path) -> Result<Self> {
        let p = base.join(format!(
            ".job-{}-{}-{}",
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)?
                .as_nanos(),
            std::process::id(),
            NEXT.fetch_add(1, Ordering::Relaxed)
        ));
        use std::os::unix::fs::DirBuilderExt;
        fs::DirBuilder::new().mode(0o700).create(&p)?;
        Ok(Self(p))
    }
}
impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}
#[derive(Debug)]
pub struct Observation {
    pub stdout: Vec<u8>,
    pub stderr: Vec<u8>,
    pub status: i32,
    pub files: std::collections::BTreeMap<PathBuf, String>,
    pub micros: u128,
}
impl Observation {
    pub fn same(&self, b: &Self) -> bool {
        self.status == b.status
            && self.stdout == b.stdout
            && self.stderr == b.stderr
            && self.files == b.files
    }
    pub fn success(self, name: &str) -> Result<Vec<u8>> {
        ensure!(
            self.status == 0,
            "{name} exited {}: {}",
            self.status,
            String::from_utf8_lossy(&self.stderr[..self.stderr.len().min(3000)])
        );
        Ok(self.stdout)
    }
}
pub fn text(p: &Path) -> Result<String> {
    p.to_str()
        .map(ToOwned::to_owned)
        .context("paths must be UTF-8")
}
pub fn peak(who: i32) -> i64 {
    // SAFETY: the kernel fills a writable rusage object.
    unsafe {
        let mut r = std::mem::zeroed();
        if libc::getrusage(who, &mut r) == 0 {
            r.ru_maxrss
        } else {
            0
        }
    }
}
fn limit(kind: libc::__rlimit_resource_t, n: u64) -> std::io::Result<()> {
    let mut r = libc::rlimit {
        rlim_cur: 0,
        rlim_max: 0,
    };
    // SAFETY: pointers reference initialized limits for this child only.
    unsafe {
        if libc::getrlimit(kind, &mut r) != 0 {
            return Err(std::io::Error::last_os_error());
        }
        r.rlim_cur = r.rlim_max.min(n);
        r.rlim_max = r.rlim_cur;
        if libc::setrlimit(kind, &r) != 0 {
            return Err(std::io::Error::last_os_error());
        }
    }
    Ok(())
}
pub fn run(
    args: &[String],
    cwd: &Path,
    tmp: &Path,
    input: &[u8],
    native: bool,
    env: &[(&str, String)],
) -> Result<Observation> {
    let start = Instant::now();
    let scratch = Scratch::new(tmp)?;
    let d = &scratch.0;
    let out = d.join("out");
    let err = d.join("err");
    let stdin = d.join("in");
    fs::write(&stdin, input)?;
    let secs = if native { 8 } else { 90 };
    let mut cmd = Command::new(&args[0]);
    cmd.args(&args[1..])
        .current_dir(cwd)
        .env_clear()
        .env("LC_ALL", "C")
        .env("TZ", "UTC")
        .env("TMPDIR", d)
        .env("HOME", d)
        .env("UBSAN_OPTIONS", "halt_on_error=1")
        .env("ASAN_OPTIONS", "detect_leaks=1:halt_on_error=1")
        .stdin(File::open(stdin)?)
        .stdout(File::create(&out)?)
        .stderr(File::create(&err)?)
        .process_group(0);
    for var in ["PATH", "LD_LIBRARY_PATH", "RUSTUP_HOME", "CARGO_HOME"] {
        if let Some(v) = std::env::var_os(var) {
            cmd.env(var, v);
        }
    }
    // rustup normally derives its location from HOME, which is private here.
    if matches!(args[0].as_str(), "rustc" | "rustfmt") && std::env::var_os("RUSTUP_HOME").is_none()
    {
        if let Some(home) = std::env::var_os("HOME") {
            cmd.env("RUSTUP_HOME", PathBuf::from(home).join(".rustup"));
        }
    }
    for (k, v) in env {
        cmd.env(k, v);
    }
    // SAFETY: child setup only changes process resource limits and no-new-privileges.
    unsafe {
        cmd.pre_exec(move || {
            limit(libc::RLIMIT_CORE, 0)?;
            limit(libc::RLIMIT_CPU, secs)?;
            limit(
                libc::RLIMIT_FSIZE,
                if native { 16 << 20 } else { 128 << 20 },
            )?;
            if native {
                limit(libc::RLIMIT_NOFILE, 64)?;
                limit(libc::RLIMIT_AS, 1 << 30)?;
            }
            if libc::prctl(libc::PR_SET_NO_NEW_PRIVS, 1, 0, 0, 0) != 0 {
                return Err(std::io::Error::last_os_error());
            }
            Ok(())
        });
    }
    // Read the compiler's AST over a bounded pipe rather than creating a
    // large transient file in the user's evidence directory.
    if !native && args.iter().any(|arg| arg == "-ast-dump=json") {
        cmd.stdout(std::process::Stdio::piped());
    }
    let mut child = cmd
        .spawn()
        .with_context(|| format!("starting {}", args[0]))?;
    const MAX_AST: u64 = 512 << 20;
    let pipe = child.stdout.take().map(|stream| {
        thread::spawn(move || -> std::io::Result<Vec<u8>> {
            use std::io::Read;
            let mut data = Vec::new();
            stream.take(MAX_AST + 1).read_to_end(&mut data)?;
            Ok(data)
        })
    });
    let status = loop {
        if let Some(s) = child.try_wait()? {
            break s;
        }
        if start.elapsed() > Duration::from_secs(secs + 1) {
            // SAFETY: child is unreaped and owns this process group.
            unsafe {
                libc::kill(-(child.id() as i32), libc::SIGKILL);
            }
            let _ = child.wait();
            bail!("timeout running {}", args[0])
        }
        thread::sleep(Duration::from_millis(2));
    };
    let stdout = if let Some(handle) = pipe {
        let data = handle
            .join()
            .map_err(|_| anyhow::anyhow!("AST reader failed"))??;
        ensure!(
            data.len() as u64 <= MAX_AST,
            "Clang JSON exceeds 512 MiB per unit"
        );
        data
    } else {
        fs::read(out)?
    };
    let micros = start.elapsed().as_micros();
    let status = status
        .code()
        .with_context(|| format!("{} terminated by signal: {status}", args[0]))?;
    Ok(Observation {
        stdout,
        stderr: fs::read(err)?,
        status,
        files: Default::default(),
        micros,
    })
}
pub fn command(args: &[String], cwd: &Path, tmp: &Path) -> Result<Vec<u8>> {
    run(args, cwd, tmp, &[], false, &[])?.success(&args[0])
}
pub fn execute(
    bin: &Path,
    base: &Path,
    input: &[u8],
    env: &[(&str, String)],
) -> Result<Observation> {
    let sandbox = Scratch::new(base)?;
    let mut obs = run(&[text(bin)?], &sandbox.0, &sandbox.0, input, true, env)?;
    let mut dirs = vec![sandbox.0.clone()];
    let mut count = 0;
    while let Some(dir) = dirs.pop() {
        for ent in fs::read_dir(dir)? {
            let e = ent?;
            let ty = e.file_type()?;
            let p = e.path();
            count += 1;
            ensure!(count <= 1024, "too many workload outputs");
            if ty.is_dir() {
                dirs.push(p);
                continue;
            }
            ensure!(ty.is_file(), "unsupported workload effect");
            obs.files.insert(
                p.strip_prefix(&sandbox.0)?.to_owned(),
                crate::hash(&fs::read(p)?),
            );
        }
    }
    Ok(obs)
}
