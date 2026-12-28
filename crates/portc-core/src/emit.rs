use crate::{graph::Graph, lower::local, model::*, process::*};
use anyhow::{ensure, Result};
use std::{fs, path::Path};
pub fn item(g: &Graph<'_>, i: usize) -> String {
    let f = g.funcs[i].1;
    let l = f.lowering.as_ref().unwrap();
    let tag = &g.tags[i];
    let mut out = String::new();
    let mut args = vec![];
    for (idx, p) in l.params.iter().enumerate() {
        let n = if idx == 0 && f.region.is_some() {
            "region".into()
        } else {
            local(&p.name)
        };
        let mut typ = p.rust.clone();
        if let Kind::View { fields, .. } = &p.kind {
            typ = format!("Record_{tag}");
            out += &format!("#[derive(Debug,Clone,Copy)]\npub struct {typ} {{\n");
            for (field, t) in fields {
                out += &format!("pub {}: {t},\n", local(field))
            }
            out += "}\n";
        }
        let arg = match p.kind {
            Kind::Value => {
                if l.body.contains(&format!("{n} = ")) {
                    format!("mut {n}: {typ}")
                } else {
                    format!("{n}: {typ}")
                }
            }
            Kind::Cell { mutable } | Kind::View { mutable, .. } => {
                format!("{n}: &{}{typ}", if mutable { "mut " } else { "" })
            }
            Kind::Slice { mutable, .. } => {
                format!("{n}: &{}[{typ}]", if mutable { "mut " } else { "" })
            }
        };
        args.push(arg)
    }
    let mut body = l.body.clone();
    for &j in &g.deps[i] {
        body = body.replace(&format!("@{}@", g.funcs[j].1.name), &g.tags[j])
    }
    let ret = if l.returns_void {
        String::new()
    } else {
        format!("->{}", l.result)
    };
    out += &format!("/// C function {}, lines {}–{}.\n", f.name, f.line, f.end);
    for req in &g.entries[i].obligations {
        out += &format!("/// * {req}\n")
    }
    out += &format!("pub fn {tag}({}) {ret} {body}\n", args.join(", "));
    out
}
pub fn crate_source(g: &Graph<'_>, verified: bool) -> String {
    let mut code = String::from(
        "#![forbid(unsafe_code)]\n#![allow(unused_parens,non_snake_case,non_camel_case_types)]\n",
    );
    let mut seen = std::collections::BTreeSet::new();
    for &i in &g.order {
        if !verified || g.entries[i].decision == Decision::AcceptedUnderConditions {
            if let Some(r) = &g.funcs[i].1.region {
                if r.linked() && seen.insert(crate::memory::synthesis::element(r)) {
                    code += &crate::memory::synthesis::declaration(r);
                }
            }
            code += &item(g, i);
        }
    }
    code
}
pub fn package(g: &Graph<'_>, dest: &Path, tmp: &Path, verified: bool) -> Result<()> {
    let src = dest.join("src");
    fs::create_dir_all(&src)?;
    let lib = src.join("lib.rs");
    fs::write(dest.join("Cargo.toml"),"[workspace]\n[package]\nname=\"reconstructed\"\nversion=\"0.1.0\"\nedition=\"2021\"\npublish=false\n")?;
    fs::write(&lib, crate_source(g, verified))?;
    if g.order.iter().any(|&i| {
        g.funcs[i].1.name == "main"
            && (!verified || g.entries[i].decision == Decision::AcceptedUnderConditions)
    }) {
        fs::write(src.join("main.rs"),"#![forbid(unsafe_code)]\nfn main() -> std::process::ExitCode {\n    std::process::ExitCode::from(reconstructed::api_main() as u8)\n}\n")?;
    }
    command(
        &[
            "rustfmt".into(),
            "--edition".into(),
            "2021".into(),
            text(&lib)?,
        ],
        tmp,
        tmp,
    )?;
    ensure!(lib.is_file(), "rustfmt removed output");
    Ok(())
}
pub fn compile(dest: &Path, tmp: &Path) -> Result<()> {
    command(
        &[
            "rustc".into(),
            "--edition=2021".into(),
            "--crate-type=lib".into(),
            "--crate-name=reconstructed".into(),
            text(&dest.join("src/lib.rs"))?,
            "-o".into(),
            text(&tmp.join("libreconstructed.rlib"))?,
        ],
        tmp,
        tmp,
    )?;
    let main = dest.join("src/main.rs");
    if main.is_file() {
        command(
            &[
                "rustc".into(),
                "--edition=2021".into(),
                text(&main)?,
                "--extern".into(),
                format!(
                    "reconstructed={}",
                    text(&tmp.join("libreconstructed.rlib"))?
                ),
                "-o".into(),
                text(&tmp.join("program"))?,
            ],
            tmp,
            tmp,
        )?;
    }
    Ok(())
}
