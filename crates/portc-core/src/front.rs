//! Retain compact source facts. A translation unit's full Clang tree dies with its worker.
use crate::{hash, lower, model::*, process::*};
use anyhow::{Context, Result};
use serde_json::Value as N;
use std::{collections::BTreeSet, fs, path::Path};

pub fn field<'a>(n: &'a N, k: &str) -> &'a str {
    n[k].as_str().unwrap_or("")
}
pub fn kind(n: &N) -> &str {
    field(n, "kind")
}
pub fn ty(n: &N) -> &str {
    let t = &n["type"];
    t["desugaredQualType"]
        .as_str()
        .unwrap_or(field(t, "qualType"))
}
pub fn kids(n: &N) -> &[N] {
    n["inner"].as_array().map(Vec::as_slice).unwrap_or_default()
}
pub fn strip(mut n: &N) -> &N {
    while matches!(kind(n), "ImplicitCastExpr" | "ParenExpr") && kids(n).len() == 1 {
        n = &kids(n)[0]
    }
    n
}
pub fn refer(n: &N) -> &str {
    field(&strip(n)["referencedDecl"], "name")
}
pub fn op(n: &N) -> &str {
    field(n, "opcode")
}
fn point(n: &N) -> &N {
    if n["expansionLoc"].is_object() {
        &n["expansionLoc"]
    } else {
        n
    }
}
fn line(pt: &N, lines: &[u64]) -> u64 {
    let p = point(pt);
    p["line"].as_u64().unwrap_or_else(|| {
        p["offset"]
            .as_u64()
            .map_or(0, |o| lines.partition_point(|x| *x < o) as u64 + 1)
    })
}
pub fn walk(n: &N, f: &mut impl FnMut(&N)) {
    f(n);
    for c in kids(n) {
        walk(c, f)
    }
}
fn short(n: &N) -> String {
    let n = strip(n);
    match kind(n) {
        "DeclRefExpr" => refer(n).to_owned(),
        "MemberExpr" => format!("{}.{}", short(&n["inner"][0]), field(n, "name")),
        "ArraySubscriptExpr" => format!("{}[]", short(&n["inner"][0])),
        "UnaryOperator" => format!("{}{}", op(n), short(&n["inner"][0])),
        "CallExpr" => format!("{}()", refer(&n["inner"][0])),
        "BinaryOperator" => format!("{}{}…", short(&n["inner"][0]), op(n)),
        _ => kind(n).to_string(),
    }
}
fn summarize(f: &mut Function, body: &N, lines: &[u64]) {
    let mut effects = BTreeSet::new();
    let mut calls = BTreeSet::new();
    let mut locals = BTreeSet::new();
    walk(body, &mut |x| {
        if kind(x) == "VarDecl" {
            locals.insert(field(x, "id").to_owned());
        }
    });
    walk(body, &mut |n| {
        *f.nodes.entry(kind(n).into()).or_default() += 1;
        let a = &n["inner"][0];
        let b = &n["inner"][1];
        let mut note = |what: &str, label: String| {
            f.accesses.push(Access {
                line: line(&n["range"]["begin"], lines),
                op: what.into(),
                name: label,
                ty: ty(n).to_owned(),
            });
        };
        match kind(n) {
            "CallExpr" => {
                let dest = strip(a);
                let callee = if kind(&dest["referencedDecl"]) == "FunctionDecl" {
                    refer(dest)
                } else {
                    "<indirect>"
                };
                calls.insert(callee.to_string());
                note("call", callee.to_string());
                let effect = match callee {
                    "malloc" | "calloc" | "aligned_alloc" | "strdup" => "allocate",
                    "realloc" => "resize",
                    "free" => "release",
                    "<indirect>" => "indirect",
                    "memmove" | "memcpy" => "bulk copy",
                    _ => "",
                };
                if !effect.is_empty() {
                    effects.insert(effect.to_owned());
                }
                for arg in &kids(n)[1..] {
                    if ty(arg).contains('*') {
                        note("pass", format!("{callee} ← {}", short(arg)));
                    }
                }
            }
            "DeclRefExpr" => {
                let d = &n["referencedDecl"];
                if kind(d) == "VarDecl" && !locals.contains(field(d, "id")) {
                    note("global", refer(n).into());
                    effects.insert("global access".into());
                }
                if kind(d) == "FunctionDecl" {
                    note("function reference", refer(n).into())
                }
            }
            "VarDecl" => {
                note("local", field(n, "name").to_string());
                if ty(n).contains('*') && !kids(n).is_empty() {
                    note(
                        "pointer binding",
                        format!("{} ← {}", field(n, "name"), short(a)),
                    );
                }
            }
            "ReturnStmt" if ty(a).contains('*') => {
                effects.insert("pointer return".into());
                note("return pointer", short(a));
            }
            "BinaryOperator" | "CompoundAssignOperator"
                if op(n) == "=" || kind(n) == "CompoundAssignOperator" =>
            {
                let ptr = ty(a).contains('*');
                let indirect = kind(strip(a)) != "DeclRefExpr";
                if indirect {
                    effects.insert("indirect write".into());
                }
                if ptr && indirect {
                    effects.insert("possible escape".into());
                }
                note(
                    if ptr { "pointer store" } else { "write" },
                    format!("{} ← {}", short(a), short(b)),
                );
            }
            "UnaryOperator" if matches!(op(n), "++" | "--") => {
                note("update", short(a));
                if kind(strip(a)) != "DeclRefExpr" {
                    effects.insert("indirect write".into());
                }
            }
            "BinaryOperator" if ty(a).contains('*') || ty(b).contains('*') => {
                if matches!(op(n), "==" | "!=" | ">" | "<" | ">=" | "<=") {
                    effects.insert("pointer comparison".into());
                    note("compare", short(n));
                } else {
                    note("offset", short(n))
                }
            }
            "ImplicitCastExpr" if field(n, "castKind") == "LValueToRValue" => {
                note("read", short(a))
            }
            "IfStmt" | "ForStmt" | "WhileStmt" | "SwitchStmt" => note("guard", kind(n).to_string()),
            "ArraySubscriptExpr" => note("index", short(n)),
            _ => {}
        }
    });
    f.effects = effects.into_iter().collect();
    f.calls = calls.into_iter().collect();
}
pub fn extract(
    c: &Command,
    tmp: &Path,
    key: String,
    includes: Vec<std::path::PathBuf>,
    logical_path: &Path,
) -> Result<Unit> {
    let bytes = command(
        &c.args("clang", &["-Xclang", "-ast-dump=json", "-fsyntax-only"])?,
        &c.dir,
        tmp,
    )?;
    // Clang can produce hundreds of MB for a single intrinsics header. Keep
    // only the wire bytes plus the current declaration's expanded tree.
    #[derive(serde::Deserialize)]
    struct Translation<'a> {
        #[serde(borrow)]
        inner: Vec<&'a serde_json::value::RawValue>,
    }
    let tree: Translation<'_> =
        serde_json::from_slice(&bytes).context("invalid Clang translation unit")?;
    let source = fs::read(&c.file)?;
    let lines = source
        .iter()
        .enumerate()
        .filter(|(_, x)| **x == b'\n')
        .map(|(i, _)| i as u64)
        .collect::<Vec<_>>();
    let mut unit = Unit {
        file: c.file.clone(),
        logical_path: logical_path.to_owned(),
        key,
        includes,
        ..Unit::default()
    };
    let mut current = String::new();
    let file = text(&c.file)?;
    let mut schemas = crate::memory::extract::Shapes::default();
    let mut types = lower::Types::default();
    for raw in tree.inner {
        let n = &serde_json::from_str::<N>(raw.get())
            .context("invalid or too deeply nested Clang node")?;
        let loc = point(&n["loc"]);
        if !field(loc, "file").is_empty() {
            current = field(loc, "file").to_owned()
        }
        types.register(n);
        schemas.register(n);
        if current != file || !loc["includedFrom"].is_null() {
            continue;
        }
        let name = field(n, "name").to_owned();
        let row = line(loc, &lines);
        if matches!(
            kind(n),
            "RecordDecl" | "EnumDecl" | "TypedefDecl" | "VarDecl" | "FunctionDecl"
        ) {
            unit.declarations.push(Decl {
                kind: kind(n).into(),
                name: name.clone(),
                line: row,
                ty: if kind(n) == "RecordDecl" {
                    field(n, "tagUsed").into()
                } else {
                    ty(n).into()
                },
                members: kids(n)
                    .iter()
                    .filter(|x| matches!(kind(x), "FieldDecl" | "EnumConstantDecl" | "ParmVarDecl"))
                    .map(|x| (field(x, "name").into(), ty(x).into()))
                    .collect(),
            });
        }
        if kind(n) != "FunctionDecl" {
            continue;
        }
        let Some(body) = kids(n).iter().find(|k| kind(k) == "CompoundStmt") else {
            continue;
        };
        let local = field(n, "storageClass") == "static";
        let id = format!(
            "{}@{}:{}",
            name,
            &hash(logical_path.as_os_str().as_encoded_bytes())[..12],
            row
        );
        let mut f = Function {
            name,
            id,
            line: row,
            end: line(&n["range"]["end"], &lines),
            local,
            signature: ty(n).into(),
            ..Function::default()
        };
        summarize(&mut f, body, &lines);
        f.pointer_origins = crate::points::origins(n);
        match lower::function(n, body, &types) {
            Ok(l) => f.lowering = Some(l),
            Err(e) => {
                f.issue = e.to_string();
                f.region = crate::memory::extract::recover(n, body, &schemas);
                if let Some(r) = &f.region {
                    f.lowering = Some(crate::memory::synthesis::lower(r));
                    f.issue.clear();
                }
            }
        }
        unit.functions.push(f)
    }
    Ok(unit)
}
