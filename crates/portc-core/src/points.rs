//! Flow-insensitive inclusion constraints for function-local pointer bindings.
//! Terms represent possible origins. A singleton set does not imply uniqueness.
use crate::front::*;
use serde_json::Value as N;
use std::collections::{BTreeMap as Map, BTreeSet as Set, VecDeque};

#[derive(Default)]
struct Solver {
    labels: Map<String, String>,
    facts: Map<String, Set<String>>,
    users: Map<String, Set<String>>,
}
impl Solver {
    fn add(&mut self, dest: &str, origin: String) {
        self.facts.entry(dest.into()).or_default().insert(origin);
    }
    fn include(&mut self, dest: &str, expr: &N) {
        let n = strip(expr);
        let a = &n["inner"][0];
        let b = &n["inner"][1];
        let id = field(&n["referencedDecl"], "id");
        match kind(n) {
            "DeclRefExpr" if self.labels.contains_key(id) => {
                self.users.entry(id.into()).or_default().insert(dest.into());
            }
            "DeclRefExpr" if kind(&n["referencedDecl"]) == "FunctionDecl" => {
                self.add(dest, format!("function {}", refer(n)))
            }
            "UnaryOperator" if op(n) == "&" && kind(strip(a)) == "DeclRefExpr" => {
                let key = field(&strip(a)["referencedDecl"], "id");
                let name = self
                    .labels
                    .get(key)
                    .cloned()
                    .unwrap_or_else(|| refer(a).into());
                self.add(dest, format!("address of {name}"));
            }
            "ConditionalOperator" => {
                self.include(dest, b);
                self.include(dest, &n["inner"][2]);
            }
            "BinaryOperator" if matches!(op(n), "+" | "-") => {
                self.include(dest, if ty(a).contains('*') { a } else { b });
                self.add(dest, "possible interior".into())
            }
            "CallExpr" if matches!(refer(a), "malloc" | "calloc" | "realloc") => {
                let site = n["range"]["begin"]["offset"]
                    .as_u64()
                    .map_or_else(|| "macro".to_string(), |p| p.to_string());
                self.add(dest, format!("{} at byte {site}", refer(a)));
                self.add(dest, "null".into());
            }
            "IntegerLiteral" if field(n, "value") == "0" => self.add(dest, "null".into()),
            "CStyleCastExpr" if ty(a).contains('*') => self.include(dest, a),
            _ => self.add(dest, "unknown".into()),
        }
    }
    fn solve(mut self) -> Map<String, Set<String>> {
        let mut q: VecDeque<_> = self.facts.keys().cloned().collect();
        while let Some(p) = q.pop_front() {
            let values = self.facts[&p].clone();
            for dest in self.users.get(&p).into_iter().flatten() {
                let f = self.facts.entry(dest.clone()).or_default();
                let prev = f.len();
                f.extend(values.iter().cloned());
                if f.len() != prev {
                    q.push_back(dest.clone())
                }
            }
        }
        self.labels
            .into_iter()
            .map(|(id, name)| {
                let mut values = self.facts.remove(&id).unwrap_or_default();
                if values.is_empty() {
                    values.insert("unknown".into());
                }
                (name, values)
            })
            .collect()
    }
}
pub fn origins(function: &N) -> Map<String, Set<String>> {
    let mut s = Solver::default();
    walk(function, &mut |n| {
        if matches!(kind(n), "VarDecl" | "ParmVarDecl") && ty(n).contains('*') {
            let id = field(n, "id");
            let name = field(n, "name");
            s.labels
                .insert(id.into(), format!("{name}#{}", s.labels.len()));
            if kind(n) == "ParmVarDecl" {
                s.add(id, format!("caller {name}"))
            }
        }
    });
    walk(function, &mut |n| {
        let a = &n["inner"][0];
        if kind(n) == "VarDecl" && s.labels.contains_key(field(n, "id")) && !kids(n).is_empty() {
            s.include(field(n, "id"), a)
        }
        if kind(n) == "BinaryOperator" && op(n) == "=" {
            let id = field(&strip(a)["referencedDecl"], "id");
            if s.labels.contains_key(id) {
                s.include(id, &n["inner"][1])
            }
        }
    });
    s.solve()
}

#[test]
fn flow_round_trip_reaches_fixed_point() {
    let mut s = Solver::default();
    for v in ["a", "b", "c"] {
        s.labels.insert(v.into(), v.into());
    }
    for (x, y) in [("a", "b"), ("b", "c"), ("c", "a")] {
        s.users.entry(x.into()).or_default().insert(y.into());
    }
    s.add("a", "caller".into());
    s.add("b", "heap".into());
    assert!(s.solve().values().all(|v| v.len() == 2));
}
