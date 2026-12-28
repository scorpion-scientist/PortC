use crate::{hash, model::*};
use std::collections::{BTreeMap, BTreeSet, VecDeque};
#[derive(Default)]
pub struct Graph<'a> {
    pub funcs: Vec<(usize, &'a Function)>,
    pub deps: Vec<Vec<usize>>,
    pub entries: Vec<Entry>,
    pub order: Vec<usize>,
    pub tags: Vec<String>,
}
fn hypotheses(f: &Function) -> Vec<String> {
    let mut out = vec![];
    let effect = |e: &str| f.effects.iter().any(|x| x == e);
    if effect("resize") {
        out.push("Vec candidate only if capacity, failure and stale views are resolved".into())
    }
    if effect("allocate") && effect("pointer return") {
        out.push(
            "returned allocation may transfer responsibility; require caller cleanup witness"
                .into(),
        )
    }
    if effect("release") {
        out.push(
            "destructor or conditional consumer; establish release obligation on every path".into(),
        )
    }
    if effect("possible escape") || effect("indirect") {
        out.push("open retention path; cannot infer temporary borrowing".into())
    }
    if effect("pointer comparison") {
        out.push("check observable identity before value substitution".into())
    }
    if f.nodes.contains_key("ArraySubscriptExpr") {
        out.push("check fixed extent, order and disjointness before borrowing a slice".into())
    }
    out
}
impl<'a> Graph<'a> {
    pub fn link(units: &'a [Unit]) -> Self {
        let mut g = Graph::default();
        let mut index: BTreeMap<(Option<usize>, &str), Vec<usize>> = BTreeMap::new();
        for (u, unit) in units.iter().enumerate() {
            for f in &unit.functions {
                let i = g.funcs.len();
                g.funcs.push((u, f));
                index
                    .entry((f.local.then_some(u), &f.name))
                    .or_default()
                    .push(i);
                let tag = if f.local {
                    format!(
                        "local_{}_{}",
                        &hash(unit.logical_path.as_os_str().as_encoded_bytes())[..10],
                        f.name
                    )
                } else {
                    format!("api_{}", f.name)
                };
                g.tags.push(tag);
            }
        }
        let n = g.funcs.len();
        let mut rev = vec![vec![]; n];
        let mut effects = vec![BTreeSet::new(); n];
        for (i, &(u, f)) in g.funcs.iter().enumerate() {
            let mut deps = vec![];
            let mut missing = vec![];
            let mut decision = Decision::PendingVerification;
            let mut reason = "awaiting independent C comparison".to_string();
            let mut obligations = vec![];
            if index[&(f.local.then_some(u), f.name.as_str())].len() != 1 {
                missing.push("duplicate definition".into())
            }
            for name in &f.calls {
                if f.name == "main"
                    && name == "puts"
                    && !index.contains_key(&(Some(u), name))
                    && !index.contains_key(&(None, name))
                {
                    continue;
                }
                if name == "main" {
                    missing.push("call to entry point".into());
                    continue;
                }

                if f.lowering
                    .as_ref()
                    .is_some_and(|l| l.owned_length.is_some())
                    && matches!(name.as_str(), "malloc" | "free")
                {
                    if index.contains_key(&(Some(u), name)) || index.contains_key(&(None, name)) {
                        missing.push("allocator replacement".into());
                    }
                    continue;
                }
                match index
                    .get(&(Some(u), name.as_str()))
                    .or_else(|| index.get(&(None, name.as_str())))
                    .map(Vec::as_slice)
                {
                    Some([j]) => {
                        deps.push(*j);
                        rev[*j].push(i)
                    }
                    _ => {
                        missing.push(name.clone());
                        effects[i].insert("unresolved target".into());
                    }
                }
            }
            effects[i].extend(f.effects.iter().cloned());
            if let Some(l) = &f.lowering {
                obligations.extend(l.constraints.clone());
                obligations.extend(l.requires.clone());
            } else {
                decision = Decision::Unsupported;
                reason = f.issue.clone();
            }
            if !missing.is_empty() {
                if f.lowering.is_some() {
                    decision = Decision::Unresolved;
                    reason = format!("open calls or linkage: {}", missing.join(", "));
                } else {
                    reason.push_str(&format!("; open calls: {}", missing.join(", ")))
                }
            }
            g.entries.push(Entry {
                id: f.id.clone(),
                file: units[u].file.clone(),
                line: f.line,
                end: f.end,
                name: f.name.clone(),
                signature: f.signature.clone(),
                decision,
                reason,
                callees: deps.iter().map(|&j| g.funcs[j].1.id.clone()).collect(),
                obligations,
                effects: vec![],
                established: vec![],
                representation: None,
                evidence: None,
                source: None,
                hypotheses: hypotheses(f),
            });
            g.deps.push(deps);
        }
        let mut q: VecDeque<_> = (0..n).collect();
        while let Some(i) = q.pop_front() {
            let delta = effects[i].clone();
            for &j in &rev[i] {
                let old = effects[j].len();
                effects[j].extend(delta.iter().cloned());
                if old < effects[j].len() {
                    q.push_back(j)
                }
            }
        }
        let mut left: Vec<_> = g.deps.iter().map(Vec::len).collect();
        q.extend((0..n).filter(|i| left[*i] == 0));
        while let Some(i) = q.pop_front() {
            if g.entries[i].decision == Decision::PendingVerification {
                for &j in &g.deps[i] {
                    if g.entries[j].decision != Decision::PendingVerification {
                        g.entries[i].decision = Decision::Unresolved;
                        g.entries[i].reason = format!("depends on ineligible {}", g.entries[j].id);
                        break;
                    }
                    if g.funcs[j]
                        .1
                        .lowering
                        .as_ref()
                        .is_some_and(|l| l.owned_length.is_some())
                    {
                        g.entries[i].decision = Decision::Unresolved;
                        g.entries[i].reason = "missing caller proof for bounded allocation".into();
                        break;
                    }
                    let source = g.funcs[i].1;
                    let dest = g.funcs[j].1;
                    let compatible = match (&source.region, &dest.region) {
                        (Some(a), Some(b)) => a.compatible(&dest.name, b),
                        (None, None) => true,
                        _ => false,
                    };
                    if !compatible {
                        g.entries[i].decision = Decision::Unresolved;
                        g.entries[i].reason = "incompatible region contract across call".into();
                        break;
                    }
                    let assumptions = g.entries[j].obligations.clone();
                    g.entries[i].obligations.extend(assumptions);
                }
                g.entries[i].obligations.sort();
                g.entries[i].obligations.dedup();
                if g.entries[i].decision == Decision::PendingVerification {
                    let l = g.funcs[i].1.lowering.as_ref().unwrap();
                    let repr = if let Some(r) = &g.funcs[i].1.region {
                        crate::memory::synthesis::select(r)
                    } else if g.funcs[i].1.name == "main" {
                        "standalone, no-input Rust entry point"
                    } else if l.owned_length.is_some() {
                        "owned Vec with fallible reservation and consuming fold"
                    } else if l
                        .params
                        .iter()
                        .any(|x| matches!(x.kind, Kind::Slice { .. }))
                    {
                        "bounded disjoint slices"
                    } else if l.params.iter().any(|x| {
                        matches!(
                            x.kind,
                            Kind::View {
                                projection: true,
                                ..
                            }
                        )
                    }) {
                        "read-only scalar projection of partial record"
                    } else if l.params.iter().any(|x| matches!(x.kind, Kind::View { .. })) {
                        "initialized record view"
                    } else if l.params.iter().any(|x| matches!(x.kind, Kind::Cell { .. })) {
                        "scoped scalar borrow"
                    } else {
                        "typed value function"
                    };
                    g.entries[i].representation = Some(repr.into());
                    g.entries[i]
                        .established
                        .push("typed subset, unique linked call closure".into());
                    g.order.push(i);
                }
            }
            for &j in &rev[i] {
                left[j] -= 1;
                if left[j] == 0 {
                    q.push_back(j)
                }
            }
        }
        for (i, e) in g.entries.iter_mut().enumerate() {
            if left[i] > 0 && e.decision == Decision::PendingVerification {
                e.decision = Decision::Unresolved;
                e.reason = "recursive dependency closure".into()
            }
            e.effects = std::mem::take(&mut effects[i]).into_iter().collect();
        }
        g
    }
    pub fn propagate(&mut self) {
        for &i in &self.order {
            if let Some(j) = self.deps[i]
                .iter()
                .find(|j| self.entries[**j].decision != Decision::AcceptedUnderConditions)
            {
                if self.entries[i].decision == Decision::AcceptedUnderConditions {
                    self.entries[i].decision = Decision::Unresolved;
                    self.entries[i].reason =
                        format!("callee {} lacks acceptance", self.entries[*j].id);
                }
            }
        }
    }
}
