//! Graph structure, region constraints, and evidence joining.
use super::*;
use crate::{graph::Graph, model::*};
use serde_json::{json, Value as Json};
use std::{collections::BTreeSet, path::Path as FilePath};

/// Iterative Kosaraju. Components are numbered in caller-first order.
fn components(edges: &[Vec<usize>]) -> Vec<usize> {
    let n = edges.len();
    let mut rev = vec![vec![]; n];
    let mut marked = vec![false; n];
    let mut finish = Vec::new();
    for (v, targets) in edges.iter().enumerate() {
        for &t in targets {
            rev[t].push(v)
        }
        let mut work = vec![(v, false)];
        while let Some((x, exit)) = work.pop() {
            if exit {
                finish.push(x);
                continue;
            }
            if std::mem::replace(&mut marked[x], true) {
                continue;
            }
            work.push((x, true));
            work.extend(edges[x].iter().map(|&t| (t, false)));
        }
    }
    let mut id = vec![usize::MAX; n];
    let mut next = 0;
    for v in finish.into_iter().rev() {
        if id[v] != usize::MAX {
            continue;
        }
        let mut stack = vec![v];
        while let Some(x) = stack.pop() {
            if id[x] == usize::MAX {
                id[x] = next;
                stack.extend(&rev[x])
            }
        }
        next += 1;
    }
    id
}
fn risks(f: &Function) -> BTreeSet<&'static str> {
    let mut facts = BTreeSet::new();
    for name in &f.calls {
        let role = match name.as_str() {
            "malloc" | "calloc" | "aligned_alloc" => "create",
            "free" => "destroy",
            "realloc" => "replace_or_retain",
            "<indirect>" => "unknown_dispatch",
            "pthread_create" | "thrd_create" => "thread_transfer",
            n if n.starts_with("pthread_") || n.starts_with("mtx_") => "synchronization",
            n if n.starts_with("__atomic_") || n.starts_with("__sync_") => "atomic",
            _ => continue,
        };
        facts.insert(role);
    }
    for (node, role) in [
        ("AtomicExpr", "atomic"),
        ("IfStmt", "guard"),
        ("ConditionalOperator", "guard"),
    ] {
        if f.nodes.contains_key(node) {
            facts.insert(role);
        }
    }
    for a in &f.accesses {
        match a.op.as_str() {
            "pointer store" | "global" | "return pointer" => {
                facts.insert("escape_possible");
            }
            "write" | "update" => {
                facts.insert("write");
            }
            "read" => {
                facts.insert("read");
            }
            _ => (),
        }
    }
    facts
}
/// Reject known multi-threaded execution before calling a single-threaded recorder.
pub(crate) fn concurrent(g: &Graph<'_>) -> bool {
    g.funcs
        .iter()
        .any(|(_, f)| risks(f).contains("thread_transfer"))
}
pub(crate) fn publish(
    dir: &FilePath,
    g: &Graph<'_>,
    units: &[Unit],
    runs: &[Json],
) -> anyhow::Result<()> {
    let scc = components(&g.deps);
    let mut members = vec![Vec::new(); g.funcs.len()];
    let mut joined = vec![BTreeSet::<&str>::new(); g.funcs.len()];
    let mut local = Vec::new();
    let mut unresolved = Vec::new();
    for (i, (_, f)) in g.funcs.iter().enumerate() {
        let mut own = risks(f);
        let open = f
            .calls
            .iter()
            .filter(|x| !g.deps[i].iter().any(|&j| g.funcs[j].1.name == **x))
            .collect::<Vec<_>>();
        if !open.is_empty() {
            own.insert("outside_graph");
        }
        unresolved.push(open);
        members[scc[i]].push(i);
        joined[scc[i]].extend(&own);
        local.push(own);
    }
    // Least union solution: collapse recursion, visit each component once in reverse.
    for c in (0..members.len()).rev() {
        for &i in &members[c] {
            for &j in &g.deps[i] {
                if c != scc[j] {
                    let delta = joined[scc[j]].clone();
                    joined[c].extend(delta);
                }
            }
        }
    }
    // Serialize one function at a time. The policy list can be much
    // larger than the retained program and is not a project-wide index.
    use std::io::Write;
    let mut out = std::io::BufWriter::new(std::fs::File::create(dir.join("memory.json"))?);
    out.write_all(br#"{"version":1,"functions":["#)?;
    for (i, (u, f)) in g.funcs.iter().enumerate() {
        let e = &g.entries[i];
        let roles = &joined[scc[i]];
        let mut holds = Vec::new();
        if roles.contains("atomic")
            || roles.contains("synchronization")
            || roles.contains("thread_transfer")
        {
            holds.push("unproven synchronization, thread access and reclamation")
        }
        if roles.contains("guard") && (roles.contains("destroy") || roles.contains("create")) {
            holds.push("resolve ownership separately on each guarded exit")
        }
        if roles.contains("outside_graph") {
            holds.push("need external effect and retention contracts for unmodeled targets")
        }
        if roles.contains("escape_possible") {
            holds.push("establish lifetime of retained and returned aliases")
        }
        let recursive = members[scc[i]].len() > 1 || g.deps[i].contains(&i);
        if i > 0 {
            out.write_all(b",")?;
        }
        serde_json::to_writer(
            &mut out,
            &json!({
                "id":e.id,"symbol":f.name,"unit":units[*u].logical_path,"line":f.line,
                "static":{"callees":e.callees,"unlinked":unresolved[i],"operations":f.accesses,"region":f.region},
                "inferred":{"origins":f.pointer_origins,"component":scc[i],"recursive":recursive,
                    "local_roles":local[i],"transitive_roles":roles},
                "synthesis":{"alternatives":f.region.as_ref().map(synthesis::choices),
                    "selected":e.representation,"verdict":e.decision},
                "assumptions":e.obligations,"questions":holds,"diagnosis":e.reason
            }),
        )?;
    }
    let observed = runs
        .iter()
        .enumerate()
        .map(|(i, r)| {
            json!({
                "run":i,"objects":format!("trace/{i}/objects.json"),
                "intervals":format!("trace/{i}/relations.json"),
                "ordered_transitions":format!("trace/{i}/events.jsonl"),
                "witness":r
            })
        })
        .collect::<Vec<_>>();
    out.write_all(br#"],"observed":"#)?;
    serde_json::to_writer(&mut out, &observed)?;
    out.write_all(b"}")?;
    out.flush()?;
    Ok(())
}

#[test]
fn cycles_and_order() {
    let ids = components(&[vec![1], vec![2], vec![1, 3], vec![], vec![4]]);
    assert_eq!(ids[1], ids[2]);
    assert!(ids[0] < ids[1] && ids[2] < ids[3]);
    assert_ne!(ids[4], ids[2]);
}
