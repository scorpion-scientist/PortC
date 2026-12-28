use serde::{Deserialize, Serialize};
use std::{collections::BTreeMap, path::PathBuf};

pub const SCHEMA: u32 = 6;
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields, default)]
pub struct Config {
    pub sources: Vec<String>,
    pub database: Option<String>,
    pub flags: Vec<String>,
    pub link: Vec<String>,
    pub compiler: Option<String>,
    pub workloads: Vec<String>,
    pub deny_allocations: Vec<u32>,
    pub roots: Vec<String>,
    pub thin: bool,
}
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Command {
    pub file: PathBuf,
    pub dir: PathBuf,
    pub flags: Vec<String>,
    pub compiler: String,
}
#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct Unit {
    pub file: PathBuf,
    pub logical_path: PathBuf,
    pub key: String,
    pub includes: Vec<PathBuf>,
    pub declarations: Vec<Decl>,
    pub functions: Vec<Function>,
}
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Decl {
    pub kind: String,
    pub name: String,
    pub line: u64,
    pub ty: String,
    pub members: Vec<(String, String)>,
}
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Access {
    pub line: u64,
    pub op: String,
    pub name: String,
    pub ty: String,
}
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct Function {
    pub name: String,
    pub id: String,
    pub line: u64,
    pub end: u64,
    pub local: bool,
    pub signature: String,
    pub calls: Vec<String>,
    pub accesses: Vec<Access>,
    pub pointer_origins: BTreeMap<String, std::collections::BTreeSet<String>>,
    pub effects: Vec<String>,
    pub nodes: BTreeMap<String, u32>,
    pub region: Option<crate::memory::Region>,
    pub lowering: Option<Lowering>,
    pub issue: String,
}
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Lowering {
    pub params: Vec<Param>,
    pub result: String,
    pub body: String,
    pub literals: Vec<u64>,
    pub returns_void: bool,
    pub owned_length: Option<usize>,
    pub requires: Vec<String>,
    pub constraints: Vec<String>,
}
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Param {
    pub name: String,
    pub rust: String,
    pub c: String,
    pub kind: Kind,
}
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Kind {
    Value,
    Cell {
        mutable: bool,
    },
    View {
        projection: bool,
        fields: Vec<(String, String)>,
        mutable: bool,
    },
    Slice {
        mutable: bool,
        count: usize,
    },
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Decision {
    Unsupported,
    Unresolved,
    PendingVerification,
    AcceptedUnderConditions,
    Rejected,
    Invalidated,
}
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Entry {
    pub id: String,
    pub file: PathBuf,
    pub line: u64,
    pub end: u64,
    pub name: String,
    pub signature: String,
    pub representation: Option<String>,
    pub decision: Decision,
    pub reason: String,
    pub callees: Vec<String>,
    pub effects: Vec<String>,
    pub obligations: Vec<String>,
    pub established: Vec<String>,
    pub evidence: Option<Evidence>,
    pub source: Option<String>,
    pub hypotheses: Vec<String>,
}
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Evidence {
    pub cases: usize,
    pub digest_c: String,
    pub digest_rust: String,
    pub first_difference: Option<String>,
    pub test: String,
    pub reused: bool,
}
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct Stats {
    pub discovered: usize,
    pub parsed: usize,
    pub analyzed: usize,
    pub cache_hits: usize,
    pub functions: usize,
    pub eligible: usize,
    pub emitted: usize,
    pub compiled: usize,
    pub verified: usize,
    pub mismatches: usize,
    pub remaining_c: usize,
    pub manual: usize,
    pub safe_private_bodies: usize,
    pub unsafe_bodies: usize,
    pub api_replacements: usize,
    pub verified_program: bool,
    pub workers: usize,
    pub comparisons: usize,
    pub verified_from_cache: usize,
    pub build_ms: u128,
    pub analysis_ms: u128,
    pub translation_ms: u128,
    pub verification_ms: u128,
    pub trace_ms: u128,
    pub wall_ms: u128,
    pub parent_peak_kib: i64,
    pub max_child_kib: i64,
}
#[derive(Debug, Serialize, Deserialize)]
pub struct Report {
    pub schema: u32,
    pub revision: String,
    pub build: String,
    pub mode: String,
    pub root: PathBuf,
    pub input: PathBuf,
    pub stale: bool,
    pub config: Config,
    pub commands: Vec<Command>,
    pub toolchain: String,
    pub stats: Stats,
    pub decisions: Vec<Entry>,
    pub files: BTreeMap<PathBuf, String>,
    pub previous: Option<String>,
    pub invalidated: Vec<String>,
    pub traces: Vec<serde_json::Value>,
    pub conditions: Vec<String>,
}
