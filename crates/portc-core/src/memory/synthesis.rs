//! Target-specific capability filtering and rendering. No source AST input.
use super::*;
use crate::{lower::local, model::*};
#[derive(Serialize)]
pub struct Choice {
    name: &'static str,
    reasons: Vec<&'static str>,
}
pub fn choices(r: &Region) -> Vec<Choice> {
    let mut out = Vec::new();
    // Cost order: no allocation or dynamic checks before runtime ownership.
    for name in [
        "shared slice + offsets",
        "exclusive slice + offsets",
        "shared arena + handles",
        "exclusive arena + handles",
        "separate references",
        "Box",
        "Rc",
        "Rc<RefCell>",
        "Weak",
        "Arc",
        "Arc<Mutex>",
        "Arc<RwLock>",
        "Pin",
        "Vec",
        "VecDeque",
        "Cow",
        "generational arena",
        "unsafe raw access",
    ] {
        let mut reasons = vec![];
        match name {
            "shared slice + offsets"
            | "exclusive slice + offsets"
            | "shared arena + handles"
            | "exclusive arena + handles" => {
                if name.contains("arena") != r.linked() {
                    reasons.push("incompatible element schema")
                }
                if r.writes() && name.starts_with("shared") {
                    reasons.push("sequenced mutation requires write authority")
                }
            }
            "separate references" if r.writes() => {
                reasons.push("cannot require pairwise disjointness")
            }
            "separate references" => {
                reasons.push("independent views lose index identity or extent contract")
            }
            "Box" | "Rc" | "Arc" | "Vec" | "VecDeque" => {
                reasons.push("no transfer of caller-owned storage")
            }
            "Rc<RefCell>" | "Arc<Mutex>" | "Arc<RwLock>" => {
                reasons.push("new runtime failure or blocking contracts")
            }
            "Weak" => reasons.push("no reference-counted owner or expiration protocol"),
            "Pin" => reasons.push("address pinning alone does not encode alias identity"),
            "Cow" => reasons.push("detachment can hide writes"),
            "generational arena" => {
                reasons.push("dominated: no slot recycling within the admitted region")
            }
            _ => reasons.push("excluded by safe output policy"),
        }
        out.push(Choice { name, reasons });
    }
    out
}
pub fn select(r: &Region) -> &'static str {
    choices(r)
        .into_iter()
        .find(|c| c.reasons.is_empty())
        .expect("fixed-region grammar always has a safe encoding")
        .name
}
pub fn element(r: &Region) -> String {
    if r.linked() {
        format!(
            "Slot_{}",
            &crate::hash(&serde_json::to_vec(&r.shape).unwrap())[..16]
        )
    } else {
        "u32".into()
    }
}
fn sort(t: &Sort) -> &'static str {
    match t {
        Sort::Identity => "usize",
        Sort::Word32 => "u32",
    }
}
pub fn declaration(r: &Region) -> String {
    let mut s = format!(
        "#[derive(Clone,Copy,Debug,Default)]\npub struct {} {{",
        element(r)
    );
    for (k, t) in &r.shape.fields {
        s += &format!("pub {}:{},", local(k), sort(t))
    }
    s + "}\n"
}
impl Region {
    fn handle(&self, p: &Path) -> String {
        let mut x = local(&self.arguments[p.root].0);
        for k in &p.links {
            x = format!("region[{x}].{}", local(k))
        }
        x
    }
    fn place(&self, p: &Path, k: &str, off: usize) -> String {
        let mut x = self.handle(p);
        if off != 0 {
            x += &format!(" + {off}")
        }
        let key = if k.is_empty() {
            String::new()
        } else {
            format!(".{}", local(k))
        };
        format!("region[{x}]{key}")
    }
    fn value(&self, v: &Value) -> String {
        match v {
            Value::Path(p) => self.handle(p),
            Value::Constant(n) => format!("{n}u32"),
            Value::Input(i) => local(&self.arguments[*i].0),
            Value::Load(p, k, d) => self.place(p, k, *d),
            Value::Equal(a, b) => format!("u32::from({} == {})", self.handle(a), self.handle(b)),
        }
    }
}
pub fn lower(r: &Region) -> Lowering {
    let policy = select(r);
    let access = if policy.starts_with("exclusive") {
        "mut "
    } else {
        ""
    };
    let mut params = vec![Param {
        name: "region".into(),
        rust: format!("&{access}[{}]", element(r)),
        kind: Kind::Value,
        c: String::new(),
    }];
    for (key, s) in &r.arguments {
        params.push(Param {
            name: key.clone(),
            rust: sort(s).into(),
            kind: Kind::Value,
            c: String::new(),
        });
    }
    let mut body = String::from("{\n");
    for op in &r.operations {
        match op {
            Operation::Store(p, k, d, v) => {
                body += &format!("{} = {};\n", r.place(p, k, *d), r.value(v))
            }
            Operation::Return(v) => body += &r.value(v),
            Operation::Forward(name, args) => {
                let vars = args
                    .iter()
                    .enumerate()
                    .map(|(i, x)| {
                        body += &format!("let arg{i} = {};\n", r.value(x));
                        format!("arg{i}")
                    })
                    .collect::<Vec<_>>()
                    .join(", ");
                body += &format!("@{name}@(region,{vars})");
            }
        }
    }
    body += "\n}";
    Lowering{params,result:if r.returns_word{"u32"}else{"()"}.into(),body,literals:vec![],returns_void:!r.returns_word,owned_length:None,
        constraints:vec!["private API, one initialized caller-owned region, no external access during operation".into()],
        requires:vec!["live non-null objects, handles preserve equality, all links and accessed offsets in bounds, no slot reuse or observable raw addresses".into()]}
}
