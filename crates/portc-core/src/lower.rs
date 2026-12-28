//! Structural lowering. Every unsupported construct has a diagnostic.
mod owned;
use crate::{front::*, model::*};
use anyhow::{bail, ensure, Context, Result};
use serde_json::Value as N;
use std::collections::{BTreeMap, BTreeSet};

#[derive(Default)]
pub struct Types {
    aliases: BTreeMap<String, String>,
    records: BTreeMap<String, Vec<(String, String)>>,
    incomplete: BTreeSet<String>,
    constants: BTreeMap<String, i128>,
}
impl Types {
    pub fn register(&mut self, n: &N) {
        let name = field(n, "name");
        match kind(n) {
            "TypedefDecl" => {
                let tag = &n["inner"][0]["ownedTagDecl"];
                let t = match (kind(tag), field(tag, "name")) {
                    ("RecordDecl", "") => field(tag, "id").to_owned(),
                    ("RecordDecl", label) if ty(n).starts_with("struct ") => {
                        format!("struct {label}")
                    }
                    _ => ty(n).to_owned(),
                };
                self.aliases.insert(name.into(), t);
            }
            "RecordDecl" if field(n, "tagUsed") == "struct" && n["completeDefinition"] == true => {
                let mut fields = vec![];
                for v in kids(n) {
                    if kind(v) != "FieldDecl"
                        || v["isBitfield"] == true
                        || ident(field(v, "name")).is_err()
                        || ty(v).contains("const")
                        || ty(v).contains("volatile")
                    {
                        continue;
                    }
                    if let Ok(r) = self.num(ty(v)) {
                        fields.push((field(v, "name").to_owned(), r.to_owned()));
                    }
                }
                if !fields.is_empty() {
                    let mut keys = vec![field(n, "id").to_owned()];
                    if !name.is_empty() {
                        keys.push(format!("struct {name}"));
                    }
                    for k in keys {
                        if fields.len() != kids(n).len() || fields.len() > 12 {
                            self.incomplete.insert(k.clone());
                        }
                        self.records.insert(k, fields.clone());
                    }
                }
            }
            "EnumDecl" => {
                let mut next = Some(0i128);
                for x in kids(n).iter().filter(|x| kind(x) == "EnumConstantDecl") {
                    if !kids(x).is_empty() {
                        next = None;
                        walk(x, &mut |z| {
                            if kind(z) == "ConstantExpr" {
                                next = field(z, "value").parse().ok()
                            }
                        });
                    }
                    if let Some(v) = next {
                        self.constants.insert(field(x, "id").into(), v);
                        next = v.checked_add(1);
                    }
                }
            }
            _ => (),
        }
    }
    fn canonical<'a>(&'a self, s: &'a str) -> &'a str {
        let mut t = s.trim().trim_start_matches("const ").trim();
        for _ in 0..10 {
            let Some(v) = self.aliases.get(t) else { break };
            if v == t {
                break;
            }
            t = v.trim_start_matches("const ").trim()
        }
        t
    }
    fn num(&self, t: &str) -> Result<&'static str> {
        Ok(match self.canonical(t) {
            "unsigned char" => "u8",
            "signed char" | "char" => "i8",
            "short" | "short int" => "i16",
            "unsigned short" | "unsigned short int" => "u16",
            "int" | "signed int" => "i32",
            "unsigned int" | "unsigned" => "u32",
            "long" | "long int" | "long long" | "long long int" => "i64",
            "unsigned long"
            | "unsigned long int"
            | "unsigned long long"
            | "unsigned long long int" => "u64",
            "float" => "f32",
            "double" => "f64",
            "_Bool" => "bool",
            _ => bail!("unsupported C type {t:?}"),
        })
    }
}
fn ident(s: &str) -> Result<()> {
    ensure!(
        s.starts_with(|c: char| c.is_ascii_alphabetic() || c == '_')
            && s.bytes().all(|c| c.is_ascii_alphanumeric() || c == b'_'),
        "unsupported identifier {s}"
    );
    Ok(())
}
pub fn local(s: &str) -> String {
    format!("v_{s}")
}
struct Lower<'a> {
    entry: bool,
    assigned: BTreeSet<String>,
    t: &'a Types,
    vars: BTreeMap<String, String>,
    literals: BTreeSet<u64>,
    params: Vec<Param>,
    req: BTreeSet<String>,
}
fn truth(expr: String, typ: &str) -> String {
    match typ {
        "bool" => expr,
        "f32" | "f64" => format!("({expr} != 0.0)"),
        _ => format!("({expr} != 0)"),
    }
}
fn cast(v: String, from: &str, to: &str) -> Result<String> {
    if from == to {
        return Ok(v);
    }
    if to == "bool" {
        return Ok(truth(v, from));
    }
    ensure!(
        !(from.starts_with('f') && !to.starts_with('f')),
        "float to integer range proof missing"
    );
    ensure!(
        !(from == "bool" && to.starts_with('f')),
        "boolean to float cast"
    );
    Ok(format!("(({v}) as {to})"))
}
impl Lower<'_> {
    fn var(&self, n: &N) -> Result<String> {
        let d = &n["referencedDecl"];
        self.vars
            .get(field(d, "id"))
            .cloned()
            .with_context(|| format!("global or unknown binding {}", field(d, "name")))
    }
    fn param(&self, n: &N) -> Result<&Param> {
        let id = self.var(strip(n))?;
        self.params
            .iter()
            .find(|p| local(&p.name) == id)
            .context("unproven pointer base")
    }
    fn place(&self, n: &N) -> Result<String> {
        ensure!(!ty(n).contains("volatile"), "volatile access");
        match kind(n) {
            "DeclRefExpr" => {
                self.t.num(ty(n))?;
                self.var(n)
            }
            "ParenExpr" => self.place(&n["inner"][0]),
            "MemberExpr" if n["isArrow"] == true => {
                let p = self.param(&n["inner"][0])?;
                let name = field(n, "name");
                let Kind::View { fields, .. } = &p.kind else {
                    bail!("non-record base")
                };
                ensure!(fields.iter().any(|(f, _)| f == name), "unknown field");
                Ok(format!("{}.{}", local(&p.name), local(name)))
            }
            "UnaryOperator" if op(n) == "*" => {
                let p = self.param(&n["inner"][0])?;
                ensure!(
                    matches!(p.kind, Kind::Cell { .. }),
                    "requires scalar pointee"
                );
                Ok(format!("(*{})", local(&p.name)))
            }
            _ => bail!("unsupported lvalue {}", kind(n)),
        }
    }
    fn condition(&mut self, n: &N) -> Result<String> {
        if ty(n).contains('*') {
            self.param(n)?;
            return Ok("true".into());
        }
        if kind(n) == "BinaryOperator" {
            let (a, b) = (&n["inner"][0], &n["inner"][1]);
            let code = op(n);
            if matches!(code, "<" | "<=" | ">" | ">=" | "==" | "!=")
                && !ty(a).contains('*')
                && !ty(b).contains('*')
            {
                return Ok(format!("({} {code} {})", self.expr(a)?, self.expr(b)?));
            }
            if matches!(code, "&&" | "||") {
                let left = self.condition(a)?;
                let right = self.condition(b)?;
                if left == "true" && code == "&&" {
                    return Ok(right);
                }
                return Ok(format!("({left} {code} {right})"));
            }
        }
        Ok(truth(self.expr(n)?, self.t.num(ty(n))?))
    }
    fn expr(&mut self, n: &N) -> Result<String> {
        let a = &n["inner"][0];
        let b = &n["inner"][1];
        let c = &n["inner"][2];
        let t = self.t.num(ty(n))?;
        match kind(n) {
            "IntegerLiteral" | "CharacterLiteral" => {
                let num = if let Some(v) = n["value"].as_u64() {
                    v
                } else {
                    field(n, "value").parse::<u64>()?
                };
                self.literals.insert(num);
                Ok(if kind(n) == "IntegerLiteral" {
                    format!("{num}{t}")
                } else {
                    format!("({num}u64 as {t})")
                })
            }
            "FloatingLiteral" => {
                let f = field(n, "value").parse::<f64>()?;
                ensure!(f.is_finite(), "nonfinite literal");
                Ok(format!("{f:?}{t}"))
            }
            "DeclRefExpr" if kind(&n["referencedDecl"]) == "EnumConstantDecl" => {
                let v = *self
                    .t
                    .constants
                    .get(field(&n["referencedDecl"], "id"))
                    .context("unbound enum")?;
                self.literals.insert(v as u64);
                Ok(format!("({v}i128 as {t})"))
            }
            "DeclRefExpr" | "MemberExpr" => self.place(n),
            "ImplicitCastExpr" | "CStyleCastExpr" => {
                ensure!(
                    matches!(
                        field(n, "castKind"),
                        "NoOp"
                            | "IntegralCast"
                            | "IntegralToFloating"
                            | "FloatingCast"
                            | "IntegralToBoolean"
                            | "FloatingToBoolean"
                            | "LValueToRValue"
                    ),
                    "unmodeled cast {}",
                    field(n, "castKind")
                );
                cast(self.expr(a)?, self.t.num(ty(a))?, t)
            }
            "ParenExpr" | "ConstantExpr" => self.expr(a),
            "UnaryOperator" => match op(n) {
                "*" => self.place(n),
                "!" => Ok(format!("((!({})) as i32)", self.condition(a)?)),
                "~" => Ok(format!("(!({}))", self.expr(a)?)),
                "+" => self.expr(a),
                "-" if t.starts_with('f') => Ok(format!("(-({}))", self.expr(a)?)),
                "-" => Ok(format!("({}).wrapping_neg()", self.expr(a)?)),
                code => bail!("side effect or unsupported unary {code}"),
            },
            "ConditionalOperator" => Ok(format!(
                "(if {} {{ {} }} else {{ {} }})",
                self.condition(a)?,
                self.expr(b)?,
                self.expr(c)?
            )),
            "BinaryOperator" => {
                let code = op(n);
                if code == "&&" || code == "||" {
                    return Ok(format!("({} as i32)", self.condition(n)?));
                }
                if matches!(code, "==" | "!=")
                    && [a, b]
                        .iter()
                        .any(|v| field(v, "castKind") == "NullToPointer")
                {
                    let p = if field(a, "castKind") == "NullToPointer" {
                        b
                    } else {
                        a
                    };
                    self.param(p)?;
                    return Ok(if code == "==" { "0i32" } else { "1i32" }.into());
                }
                if matches!(code, "<<" | ">>") {
                    ensure!(kind(b) == "IntegerLiteral", "shift needs a literal bound");
                    let amount = field(b, "value").parse::<u32>()?;
                    ensure!(amount < t[1..].parse::<u32>()?, "shift exceeds word width");
                    self.req.insert("signed shifts must be defined in C".into());
                    return Ok(format!("(({}) {code} {amount})", self.expr(a)?));
                }
                let left = self.expr(a)?;
                let right = self.expr(b)?;
                if matches!(code, "==" | "!=" | "<" | "<=" | ">" | ">=") {
                    return Ok(format!("((({left}) {code} ({right})) as i32)"));
                }
                self.binary(code, left, right, t)
            }
            "CallExpr" => {
                let name = refer(a);
                ident(name)?;
                ensure!(
                    kind(&strip(a)["referencedDecl"]) == "FunctionDecl",
                    "unresolved indirect call"
                );
                let args = kids(n)[1..]
                    .iter()
                    .map(|k| self.expr(k))
                    .collect::<Result<Vec<_>>>()?;
                Ok(format!("@{name}@({})", args.join(", ")))
            }
            k => bail!("unsupported expression {k}"),
        }
    }
    fn binary(&mut self, code: &str, l: String, r: String, t: &str) -> Result<String> {
        if t.starts_with('f') {
            ensure!(
                matches!(code, "+" | "-" | "*" | "/"),
                "unsupported float op"
            );
            self.req.insert("finite operands and results, default rounding, no observable FP flags or contraction".into());
            return Ok(format!("(({l}) {code} ({r}))"));
        }
        let method = match code {
            "+" => "add",
            "-" => "sub",
            "*" => "mul",
            "&" | "|" | "^" => return Ok(format!("(({l}) {code} ({r}))")),
            _ => bail!("operator {code} needs definedness or effect proof"),
        };
        if t.starts_with('i') {
            self.req
                .insert("signed arithmetic must be defined in C".into());
        }
        Ok(format!("({l}).wrapping_{method}({r})"))
    }
    fn stmt(&mut self, n: &N) -> Result<String> {
        let a = &n["inner"][0];
        let b = &n["inner"][1];
        let c = &n["inner"][2];
        Ok(match kind(n) {
            "CompoundStmt" => format!(
                "{{\n{}\n}}",
                kids(n)
                    .iter()
                    .map(|x| self.stmt(x))
                    .collect::<Result<Vec<_>>>()?
                    .join("\n")
            ),
            "ReturnStmt" => {
                if kids(n).is_empty() {
                    "return;".into()
                } else {
                    format!("return {};", self.expr(a)?)
                }
            }
            "ForStmt" => self.counted(n)?,
            "BreakStmt" => "break;".into(),
            "ContinueStmt" => "continue;".into(),
            "IfStmt" => {
                let cond = self.condition(a)?;
                let then = self.stmt(b)?;
                let alt = if kids(n).len() == 3 {
                    format!(" else {{ {} }}", self.stmt(c)?)
                } else {
                    String::new()
                };
                format!("if {cond} {{ {then} }}{alt}")
            }
            "DeclStmt" => {
                let mut s = String::new();
                for v in kids(n) {
                    ensure!(
                        kind(v) == "VarDecl"
                            && field(v, "storageClass").is_empty()
                            && kids(v).len() == 1,
                        "require initialized automatic scalar"
                    );
                    let name = field(v, "name");
                    ident(name)?;
                    let expr = self.expr(&v["inner"][0])?;
                    let t = self.t.num(ty(v))?;
                    let var = local(name);
                    ensure!(!self.vars.values().any(|x| x == &var), "shadowed local");
                    self.vars.insert(field(v, "id").into(), var.clone());
                    let mutable = if self.assigned.contains(field(v, "id")) {
                        "mut "
                    } else {
                        ""
                    };
                    s.push_str(&format!("let {mutable}{var}: {t} = {expr};\n"))
                }
                s
            }
            "BinaryOperator" if op(n) == "=" => format!("{} = {};", self.place(a)?, self.expr(b)?),
            "CompoundAssignOperator" => {
                let t = self.t.num(ty(a))?;
                ensure!(
                    self.t.num(field(&n["computeResultType"], "qualType"))? == t,
                    "compound conversion needs promotion proof"
                );
                let place = self.place(a)?;
                let rhs = self.expr(b)?;
                let r = self.binary(op(n).trim_end_matches('='), place.clone(), rhs, t)?;
                format!("{place} = {r};")
            }
            "UnaryOperator" if matches!(op(n), "++" | "--") => {
                let t = self.t.num(ty(a))?;
                ensure!(t != "bool" && !t.starts_with('f'), "unsupported increment");
                let l = self.place(a)?;
                let v = self.binary(&op(n)[..1], l.clone(), "1".into(), t)?;
                format!("{l} = {v};")
            }
            "CallExpr" if self.entry && refer(a) == "puts" && kids(n).len() == 2 => {
                let v = strip(b);
                ensure!(
                    kind(v) == "StringLiteral"
                        && kind(&strip(a)["referencedDecl"]) == "FunctionDecl",
                    "only literal puts in entry point"
                );
                let text = serde_json::from_str::<String>(field(v, "value"))
                    .context("non-portable output escape")?;
                ensure!(
                    text.is_ascii() && !text.contains('\0'),
                    "unsupported output bytes"
                );
                let quoted = format!("{text:?}").replace('@', "\\x40");
                format!("println!(\"{{}}\",{quoted});")
            }
            "NullStmt" => String::new(),
            _ => bail!("unsupported statement {} {}", kind(n), op(n)),
        })
    }
}

fn returns(n: &N) -> bool {
    match kind(n) {
        "ReturnStmt" => true,
        "IfStmt" => kids(n).len() == 3 && returns(&n["inner"][1]) && returns(&n["inner"][2]),
        "CompoundStmt" => kids(n).iter().any(returns),
        _ => false,
    }
}
fn singleton(n: &N) -> &N {
    if kind(n) == "CompoundStmt" && kids(n).len() == 1 {
        &kids(n)[0]
    } else {
        n
    }
}
fn ref_id(x: &N) -> &str {
    field(&strip(x)["referencedDecl"], "id")
}
impl Lower<'_> {
    fn counted(&mut self, n: &N) -> Result<String> {
        let [init, _, test, step, body] = kids(n) else {
            bail!("incomplete loop")
        };
        let i = &init["inner"][0];
        let id = field(i, "id");
        ensure!(
            kind(init) == "DeclStmt"
                && kids(init).len() == 1
                && kind(i) == "VarDecl"
                && ty(i) == "unsigned int"
                && kids(i).len() == 1
                && field(i, "storageClass").is_empty()
                && op(test) == "<"
                && ref_id(&test["inner"][0]) == id
                && op(step) == "++"
                && ref_id(&step["inner"][0]) == id,
            "require simple unsigned counter"
        );
        let begin = strip(&i["inner"][0]);
        let limit = strip(&test["inner"][1]);
        ensure!(
            kind(begin) == "IntegerLiteral"
                && field(begin, "value") == "0"
                && kind(limit) == "IntegerLiteral",
            "require literal loop bounds"
        );
        let end = field(limit, "value").parse::<u32>()?;
        ensure!(end <= 4096, "loop budget exceeded");
        let mut modified = false;
        walk(body, &mut |x| {
            if (kind(x) == "CompoundAssignOperator" || matches!(op(x), "=" | "++" | "--" | "&"))
                && ref_id(&x["inner"][0]) == id
            {
                modified = true;
            }
        });
        ensure!(!modified, "loop index changed or exposed");
        let name = field(i, "name");
        ident(name)?;
        let var = local(name);
        ensure!(!self.vars.values().any(|x| x == &var), "shadowed index");
        self.vars.insert(id.to_string(), var.clone());
        let block = self.stmt(body)?;
        self.vars.remove(id);
        Ok(format!("for {var} in 0u32..{end} {{ {block} }}"))
    }
    fn copy_loop(&mut self, body: &N) -> Result<Option<String>> {
        let s = singleton(body);
        if kind(s) != "ForStmt" {
            return Ok(None);
        }
        let k = kids(s);
        ensure!(
            k.len() == 5 && kids(&k[0]).len() == 1 && kind(&k[0]) == "DeclStmt",
            "require explicit loop initialization"
        );
        let i = &k[0]["inner"][0];
        let (cond, step, assign) = (&k[2], &k[3], singleton(&k[4]));
        let idx = field(i, "id");
        ensure!(
            kind(i) == "VarDecl"
                && field(i, "storageClass").is_empty()
                && self.t.num(ty(i))?.starts_with('u')
                && field(strip(&i["inner"][0]), "value") == "0",
            "require unsigned zero-based copy"
        );
        let limit = &cond["inner"][1];
        ensure!(
            op(cond) == "<"
                && ref_id(&cond["inner"][0]) == idx
                && self.t.num(ty(strip(limit)))? == self.t.num(ty(i))?
                && op(step) == "++"
                && ref_id(&step["inner"][0]) == idx,
            "require unit stride and common bound type"
        );
        let count = self
            .params
            .iter()
            .position(|p| p.name == refer(limit))
            .context("bound is not an input")?;
        ensure!(
            op(assign) == "=" && kind(assign) == "BinaryOperator",
            "require simple element assignment"
        );
        let mut pair = vec![];
        for (j, x) in kids(assign).iter().enumerate() {
            let x = strip(x);
            ensure!(
                kind(x) == "ArraySubscriptExpr" && ref_id(&x["inner"][1]) == idx,
                "unproven contiguous access"
            );
            let base = &x["inner"][0];
            let p = self.param(base)?;
            ensure!(
                matches!(p.kind, Kind::Cell { .. }) && self.t.num(ty(x))? == p.rust,
                "not a scalar array"
            );
            pair.push((p.name.clone(), p.rust.clone(), j == 0));
        }
        ensure!(
            self.params.len() == 3
                && pair.len() == 2
                && pair[0].0 != pair[1].0
                && pair[0].1 == pair[1].1,
            "require two distinct equal-typed spans and length"
        );
        for (n, _, mutable) in &pair {
            self.params.iter_mut().find(|p| p.name == *n).unwrap().kind = Kind::Slice {
                mutable: *mutable,
                count,
            };
        }
        self.req.insert(
            "disjoint, initialized live spans of at least count elements; no outside writes".into(),
        );
        let n = local(&self.params[count].name);
        let to = local(&pair[0].0);
        let from = local(&pair[1].0);
        Ok(Some(format!(
            "{{let len={n} as usize; {to}[..len].copy_from_slice(&{from}[..len]);}}"
        )))
    }
}
pub fn function(f: &N, body: &N, t: &Types) -> Result<Lowering> {
    let name = field(f, "name");
    ident(name)?;
    let entry = name == "main";
    ensure!(
        f["variadic"] != true && !ty(f).contains("..."),
        "variadic ABI"
    );
    ensure!(
        !kids(f).iter().any(|n| kind(n).ends_with("Attr")),
        "function attributes require review"
    );
    let sig = ty(f).split('(').next().unwrap_or("").trim();
    let void = sig == "void";
    let result = if void { "()" } else { t.num(sig)? };
    ensure!(void || returns(body), "missing return path");
    let mut assigned = BTreeSet::new();
    walk(body, &mut |n| {
        if kind(n) == "CompoundAssignOperator" || matches!(op(n), "=" | "++" | "--") {
            assigned.insert(ref_id(&n["inner"][0]).to_string());
        }
    });
    let mut cx = Lower {
        assigned,
        entry,
        t,
        vars: BTreeMap::new(),
        literals: BTreeSet::new(),
        params: vec![],
        req: BTreeSet::new(),
    };
    let mut ptrs = 0;
    for p in kids(f).iter().filter(|n| kind(n) == "ParmVarDecl") {
        let id = field(p, "name");
        ident(id)?;
        let c = ty(p);
        ensure!(
            !c.contains("volatile") && !c.contains("_Atomic"),
            "volatile or atomic parameter"
        );
        let (rust, k) = if let Some(inner) = c.trim_end_matches(" restrict").strip_suffix('*') {
            ptrs += 1;
            let mutable = !inner.trim_start().starts_with("const ");
            let canonical = t.canonical(inner);
            if let Some(fields) = t.records.get(canonical) {
                let projection = t.incomplete.contains(canonical);
                let fields = if projection {
                    // Retain only directly observed scalar fields. Any write through
                    // a member or unmodeled access prevents a borrowed snapshot.
                    let mut used = BTreeSet::new();
                    let mut writes = false;
                    walk(body, &mut |n| {
                        if kind(n) == "MemberExpr"
                            && n["isArrow"] == true
                            && ref_id(&n["inner"][0]) == field(p, "id")
                        {
                            used.insert(field(n, "name").to_owned());
                        }
                        if (matches!(op(n), "=" | "++" | "--")
                            || kind(n) == "CompoundAssignOperator")
                            && kind(strip(&n["inner"][0])) == "MemberExpr"
                        {
                            writes = true
                        }
                    });
                    let selected = fields
                        .iter()
                        .filter(|(key, _)| used.contains(key))
                        .cloned()
                        .collect::<Vec<_>>();
                    ensure!(
                        !writes
                            && !used.is_empty()
                            && selected.len() == used.len()
                            && used.len() <= 12,
                        "unmodeled field or mutation in partial view"
                    );
                    cx.req.insert("read-only field projection from a live record, omitted fields unobserved, owner remains external".into());
                    selected
                } else {
                    fields.clone()
                };
                (
                    "View",
                    Kind::View {
                        projection,
                        fields,
                        mutable: mutable && !projection,
                    },
                )
            } else {
                (t.num(inner)?, Kind::Cell { mutable })
            }
        } else {
            (t.num(c)?, Kind::Value)
        };
        cx.vars.insert(field(p, "id").into(), local(id));
        cx.params.push(Param {
            name: id.into(),
            rust: rust.into(),
            c: c.into(),
            kind: k,
        });
    }
    if entry {
        ensure!(
            cx.params.is_empty() && result == "i32",
            "only an int entry point without arguments is supported"
        );
        cx.req.insert("standalone process, no inputs, literal output to working stdout, no startup or shutdown effects".into());
    }
    ensure!(cx.params.len() <= 10, "more than ten parameters");
    let mut owned_length = None;
    let owned = if ptrs == 0 && result == "u32" {
        cx.owned(body)?
    } else {
        None
    };
    let lowered = if let Some((code, len)) = owned {
        owned_length = Some(len);
        code
    } else if let Some(code) = if ptrs == 2 && void {
        cx.copy_loop(body)?
    } else {
        None
    } {
        code
    } else {
        ensure!(ptrs <= 1, "multiple alias or extent obligations");
        if ptrs > 0 {
            cx.req.insert("non-null, aligned, initialized single object with exclusive mutable or shared read access for the call".into());
        }
        let mut block = cx.stmt(body)?;
        if !void && kids(body).last().is_some_and(|n| kind(n) == "ReturnStmt") {
            if let Some((prefix, expr)) = block.rsplit_once("return ") {
                if let Some(tail) = expr.strip_suffix(";\n}") {
                    block = format!("{prefix}{tail}\n}}");
                }
            }
        }
        block
    };
    ensure!(!void || ptrs > 0, "no observable scalar result");
    Ok(Lowering {
        params: cx.params,
        result: result.into(),
        body: lowered,
        literals: cx.literals.into_iter().collect(),
        returns_void: void,
        owned_length,
        requires: cx.req.into_iter().collect(),
        constraints: vec!["private API only, all input expressions have defined C behavior".into()],
    })
}
