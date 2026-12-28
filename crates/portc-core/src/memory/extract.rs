//! Exact subset of side-effect-free typed paths, followed by sequenced updates.
use super::*;
use crate::front::*;
use serde_json::Value as N;
use std::collections::BTreeMap;
#[derive(Default)]
pub(crate) struct Shapes(BTreeMap<String, Shape>);
impl Shapes {
    pub fn register(&mut self, n: &N) {
        if kind(n) != "RecordDecl"
            || n["completeDefinition"] != true
            || field(n, "tagUsed") != "struct"
        {
            return;
        }
        let label = field(n, "name").to_owned();
        if !simple(&label) {
            return;
        }
        let mut fields = vec![];
        for x in kids(n) {
            let name = field(x, "name");
            if kind(x) != "FieldDecl"
                || !simple(name)
                || x["isBitfield"] == true
                || !kids(x).is_empty()
            {
                return;
            }
            let sort = if ty(x) == "unsigned int" {
                Sort::Word32
            } else if ty(x) == format!("struct {label} *") {
                Sort::Identity
            } else {
                return;
            };
            fields.push((name.into(), sort));
        }
        if fields.len() <= 6 && fields.iter().any(|(_, t)| *t == Sort::Identity) {
            self.0
                .insert(format!("struct {label} *"), Shape { label, fields });
        }
    }
}
fn simple(s: &str) -> bool {
    !s.is_empty() && s.bytes().all(|x| x.is_ascii_alphanumeric() || x == b'_')
}
fn child(n: &N, i: usize) -> &N {
    &n["inner"][i]
}
struct Read<'a> {
    ids: Vec<&'a str>,
    args: Vec<(String, Sort)>,
    shape: Shape,
}
impl Read<'_> {
    fn arg(&self, n: &N, t: Sort) -> Option<usize> {
        let i = self
            .ids
            .iter()
            .position(|id| *id == field(&strip(n)["referencedDecl"], "id"))?;
        (self.args[i].1 == t).then_some(i)
    }
    fn path(&self, n: &N) -> Option<Path> {
        let n = strip(n);
        if let Some(root) = self.arg(n, Sort::Identity) {
            return Some(Path {
                root,
                links: vec![],
            });
        }
        let (mut p, k, _, t) = self.place(n)?;
        if t != Sort::Identity {
            return None;
        }
        p.links.push(k);
        Some(p)
    }
    fn place(&self, n: &N) -> Option<(Path, String, usize, Sort)> {
        let n = strip(n);
        if !matches!(
            kind(n),
            "UnaryOperator" | "ArraySubscriptExpr" | "MemberExpr"
        ) {
            return None;
        }
        let p = self.path(child(n, 0))?;
        if self.shape.fields.is_empty() {
            let off = match kind(n) {
                "UnaryOperator" if op(n) == "*" => 0,
                "ArraySubscriptExpr" if kind(child(n, 1)) == "IntegerLiteral" => {
                    field(child(n, 1), "value").parse::<usize>().ok()?
                }
                _ => return None,
            };
            return (off <= 3).then_some((p, String::new(), off, Sort::Word32));
        }
        if kind(n) != "MemberExpr" || n["isArrow"] != true {
            return None;
        }
        let (k, t) = self
            .shape
            .fields
            .iter()
            .find(|(k, _)| k == field(n, "name"))?;
        Some((p, k.clone(), 0, t.clone()))
    }
    fn value(&self, n: &N) -> Option<Value> {
        let n = strip(n);
        if ty(n).contains('*') {
            return self.path(n).map(Value::Path);
        }
        if let Some(i) = self.arg(n, Sort::Word32) {
            return Some(Value::Input(i));
        }
        if kind(n) == "IntegerLiteral" {
            return Some(Value::Constant(field(n, "value").parse().ok()?));
        }
        if op(n) == "==" {
            return Some(Value::Equal(
                self.path(child(n, 0))?,
                self.path(child(n, 1))?,
            ));
        }
        let (p, k, d, t) = self.place(n)?;
        (t == Sort::Word32).then_some(Value::Load(p, k, d))
    }
}
pub fn recover(f: &N, body: &N, types: &Shapes) -> Option<Region> {
    let result = ty(f).split_once('(')?.0.trim();
    if !matches!(result, "unsigned int" | "void")
        || !simple(field(f, "name"))
        || f["variadic"] == true
        || kids(f).iter().any(|x| kind(x).ends_with("Attr"))
    {
        return None;
    }
    let mut shape = None;
    let mut args = vec![];
    let mut ids = vec![];
    for x in kids(f).iter().filter(|x| kind(x) == "ParmVarDecl") {
        let name = field(x, "name");
        if !simple(name) || !kids(x).is_empty() {
            return None;
        }
        let t = if ty(x) == "unsigned int" {
            Sort::Word32
        } else {
            let s = if ty(x) == "unsigned int *" {
                Shape {
                    label: String::new(),
                    fields: vec![],
                }
            } else {
                types.0.get(ty(x))?.clone()
            };
            if shape.as_ref().is_some_and(|q| q != &s) {
                return None;
            }
            shape = Some(s);
            Sort::Identity
        };
        args.push((name.into(), t));
        ids.push(field(x, "id"));
    }
    let r = Read {
        args,
        ids,
        shape: shape?,
    };
    let roots = r.args.iter().filter(|(_, t)| *t == Sort::Identity).count();
    if !(1..=3).contains(&roots) || r.args.len() > 6 || (roots == 1 && r.shape.fields.is_empty()) {
        return None;
    }
    let mut ops = vec![];
    for (i, n) in kids(body).iter().enumerate() {
        match kind(n) {
            "BinaryOperator" if op(n) == "=" => {
                let (p, k, d, t) = r.place(child(n, 0))?;
                let v = r.value(child(n, 1))?;
                if (t == Sort::Identity) != matches!(v, Value::Path(_)) {
                    return None;
                }
                ops.push(Operation::Store(p, k, d, v))
            }
            "ReturnStmt" if result == "unsigned int" && i + 1 == kids(body).len() => {
                let v = strip(child(n, 0));
                if kind(v) == "CallExpr" {
                    let callee = strip(child(v, 0));
                    if kind(&callee["referencedDecl"]) != "FunctionDecl" || !simple(refer(callee)) {
                        return None;
                    }
                    let args = kids(v)[1..]
                        .iter()
                        .map(|x| r.value(x))
                        .collect::<Option<Vec<_>>>()?;
                    ops.push(Operation::Forward(refer(callee).into(), args))
                } else {
                    let expr = r.value(v)?;
                    if matches!(expr, Value::Path(_)) {
                        return None;
                    }
                    ops.push(Operation::Return(expr))
                }
            }
            _ => return None,
        }
    }
    if ops.is_empty() || (result != "void" && matches!(ops.last(), Some(Operation::Store(..)))) {
        return None;
    }
    Some(Region {
        shape: r.shape,
        arguments: r.args,
        operations: ops,
        returns_word: result != "void",
    })
}
