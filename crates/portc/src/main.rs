use anyhow::{bail, ensure, Context, Result};
use portc_core::{model::Report, Mode, Request};
use std::{env, path::PathBuf};

const HELP: &str = "PortC · deterministic C to Rust reconstruction
  portc analyze|build|trace|translate|verify|migrate INPUT --output STORE [--workers N]
  portc status|report|memory|rollback STORE
  portc explain STORE FUNCTION
Options
  --verify       run behavioral checks with migrate
  --trace        collect LLVM evidence before verification with migrate --verify
  --trust        permit native execution on a trusted project
  --clean        bypass prior unit and verification reuse
  --json         print the complete JSON report
  --quiet        suppress progress
INPUT is a .c file or project directory. See README.md for the supported contract.";

fn show(r: &Report, out: &std::path::Path, json: bool) -> Result<()> {
    if json {
        println!("{}", serde_json::to_string_pretty(r)?);
        return Ok(());
    }
    if r.stale {
        println!("STALE INPUTS · historical revision only, rerun verification");
    }
    let s = &r.stats;
    println!("{}  revision {}\n  {} units ({} cached) · {} functions · {} eligible\n  {} emitted · {} compiled · {} verified Rust bodies · {} mismatches\n  {} comparisons · {} ms · {} original C bodies retained",r.mode,r.revision,s.analyzed,s.cache_hits,s.functions,s.eligible,s.emitted,s.compiled,s.verified,s.mismatches,s.comparisons,s.wall_ms,s.remaining_c);
    if s.verified_program {
        println!("  standalone process matched · verified/src/main.rs");
    }
    for (i, t) in r.traces.iter().enumerate() {
        println!(
            "  workload {i} · {} events · {} heap epochs · {} remaining · {} dropped",
            t["events"], t["heap_epochs"], t["live_heaps"], t["dropped"]
        );
    }
    for e in r.decisions.iter().take(12) {
        println!(
            "  {:24} {:?}  {}",
            e.name,
            e.decision,
            e.reason.lines().next().unwrap_or_default()
        );
    }
    println!("Evidence  {}", out.join("runs").join(&r.revision).display());
    Ok(())
}
fn main() -> Result<()> {
    let mut args = env::args().skip(1);
    let action = args.next().unwrap_or_else(|| "--help".into());
    if matches!(action.as_str(), "help" | "-h" | "--help") {
        println!("{HELP}");
        return Ok(());
    }
    if action == "--version" {
        println!("portc {}", env!("CARGO_PKG_VERSION"));
        return Ok(());
    }
    let input = PathBuf::from(args.next().context(HELP)?);
    if matches!(
        action.as_str(),
        "status" | "report" | "memory" | "rollback" | "explain"
    ) {
        let r = portc_core::status(&input, action == "rollback")?;
        if action == "memory" {
            ensure!(!r.stale, "stale memory evidence, reanalyze inputs");
            let path = input.join("runs").join(r.revision).join("memory.json");
            println!("{}", std::fs::read_to_string(path)?);
            return Ok(());
        }
        if action == "explain" {
            let name = args.next().context("provide a function")?;
            let matches: Vec<_> = r
                .decisions
                .iter()
                .filter(|e| e.name == name || e.id == name)
                .collect();
            ensure!(!matches.is_empty(), "function not indexed");
            println!("{}", serde_json::to_string_pretty(&matches)?);
            return Ok(());
        }
        return show(
            &r,
            &input,
            action == "report" || args.any(|f| f == "--json"),
        );
    }
    let mut req = Request {
        input,
        output: PathBuf::new(),
        mode: match action.as_str() {
            "analyze" => Mode::Analyze,
            "build" => Mode::Build,
            "trace" => Mode::Trace,
            "translate" | "migrate" => Mode::Translate,
            "verify" => Mode::Verify,
            _ => bail!("unknown command {action}\n{HELP}"),
        },
        workers: 2,
        trust: false,
        clean: false,
        quiet: false,
    };
    let mut json = false;
    let mut trace = false;
    while let Some(a) = args.next() {
        match a.as_str() {
            "--output" | "-o" => req.output = args.next().context("missing directory")?.into(),
            "--workers" | "-j" => {
                req.workers = args.next().context("missing worker count")?.parse()?
            }
            "--trust" => req.trust = true,
            "--verify" if action == "migrate" => req.mode = Mode::Verify,
            "--trace" if action == "migrate" => trace = true,
            "--clean" => req.clean = true,
            "--json" => json = true,
            "--quiet" => req.quiet = true,
            _ => bail!("unknown option {a}"),
        }
    }
    ensure!(
        !req.output.as_os_str().is_empty(),
        "choose an output store with --output"
    );
    if trace {
        ensure!(
            req.mode == Mode::Verify,
            "use migrate --trace with --verify or the separate trace command"
        );
        req.mode = Mode::TraceVerify;
    }
    let report = portc_core::run(&req)?;
    show(&report, &req.output, json)?;
    ensure!(report.stats.mismatches == 0, "behavioral mismatch");
    Ok(())
}
