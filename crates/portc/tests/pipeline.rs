use portc_core::model::{Decision::*, Report};
use std::{
    fs,
    path::PathBuf,
    process::{Command, Output},
};

struct Fixture(PathBuf);
impl Fixture {
    fn new(name: &str) -> Self {
        let p = std::env::temp_dir().join(format!(
            "portc {name}-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        fs::create_dir(&p).unwrap();
        Self(p)
    }
    fn set(&self, name: &str, content: &str) {
        fs::write(self.0.join(name), content).unwrap();
    }
    fn cmd(&self, args: &[&str]) -> Output {
        Command::new(env!("CARGO_BIN_EXE_portc"))
            .args(args)
            .current_dir(&self.0)
            .output()
            .unwrap()
    }
    fn check(&self, args: &[&str]) -> Report {
        let o = self.cmd(args);
        assert!(o.status.success(), "{}", String::from_utf8_lossy(&o.stderr));
        serde_json::from_slice(&o.stdout).unwrap()
    }
    fn verify(&self) -> Report {
        self.check(&[
            "migrate", ".", "--verify", "--trust", "--json", "-o", "store",
        ])
    }
}
impl Drop for Fixture {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

#[test]
fn stale_inputs_revocation_and_rollback() {
    let t = Fixture::new("stale");
    t.set("defs.h", "#define RATE 2u\n");
    t.set(
        "base.c",
        "#include \"defs.h\"\nunsigned f(unsigned x){return x*RATE;}\n",
    );
    t.set(
        "caller.c",
        "unsigned f(unsigned); unsigned g(unsigned y){return f(y)+1u;}\n",
    );
    t.set("extra.c", "unsigned untouched(unsigned x){return x;}");
    let first = t.verify();
    assert_eq!((first.stats.verified, first.stats.parsed), (3, 3));
    let warm = t.verify();
    assert_eq!(
        (warm.stats.cache_hits, warm.stats.verified_from_cache),
        (3, 3)
    );
    t.set("defs.h", "#define RATE 4u\n");
    let old = t.check(&["report", "store"]);
    assert!(old.stale && old.decisions.iter().all(|x| x.decision == Invalidated));
    let new = t.verify();
    assert_eq!(
        (
            new.stats.verified,
            new.stats.cache_hits,
            new.stats.verified_from_cache
        ),
        (3, 2, 1)
    );
    let clean = t.check(&[
        "verify", ".", "--json", "--trust", "--clean", "-o", "store", "-j", "1",
    ]);
    let lib = |r: &Report| {
        fs::read(
            t.0.join("store/runs")
                .join(&r.revision)
                .join("verified/src/lib.rs"),
        )
        .unwrap()
    };
    assert_eq!(lib(&new), lib(&clean));
    assert_ne!(lib(&new), lib(&first));
    assert_eq!(new.build, clean.build);
    assert_eq!(
        t.check(&["rollback", "store", "--json"]).revision,
        new.revision
    );
    t.set("broken.c", "void bad(");
    assert!(!t.cmd(&["analyze", ".", "-o", "store"]).status.success());
    let held = t.check(&["report", "store"]);
    assert!(held.stale);
    assert_eq!(held.revision, new.revision);
    t.set(
        &format!("store/runs/{}/verified/src/lib.rs", new.revision),
        "// manual edit",
    );
    assert!(!t.cmd(&["report", "store"]).status.success());
    assert_eq!(lib(&new), b"// manual edit");
}

#[test]
fn safety_barriers_and_pending_are_distinct() {
    let t = Fixture::new("barriers");
    t.set(
        "a.c",
        r#"
unsigned hook(unsigned (*f)(unsigned),unsigned x) {return f(x);}
int alias(int *p,int *q){*p=1;return *q;}
int rec(int n){return n?rec(n-1):0;}
int ext(int);
int depends(int x){return ext(x);}
int fresh(int n){return n<5?n:5;}
"#,
    );
    assert!(!t.cmd(&["verify", "a.c", "-o", "store"]).status.success());
    assert!(!t.0.join("store").exists());
    let mut r = t.check(&["translate", "a.c", "--json", "-o", "store"]);
    assert_eq!((r.stats.verified, r.stats.compiled), (0, 1));
    assert_eq!(
        r.decisions
            .drain(..)
            .map(|x| x.decision)
            .collect::<Vec<_>>(),
        [
            Unsupported,
            Unsupported,
            Unresolved,
            Unresolved,
            PendingVerification
        ]
    );
    t.set("portc.json", r#"{"flags":["-Xclang","-load"]}"#);
    assert!(!t.cmd(&["analyze", ".", "-o", "store"]).status.success());
    t.set("portc.json", r#"{"flags":[]}"#);
    assert!(!t.cmd(&["build", ".", "-o", "."]).status.success());
}
#[test]
fn isolate_bad_arithmetic_and_propagate_holds() {
    let t = Fixture::new("trap");
    t.set(
        "x.c",
        "int bad(int x){return 2147483647+x;} unsigned ok(unsigned x){return x+1u;}",
    );
    t.set("y.c", "int bad(int); int sub(void){return bad(0);}");
    let r = t.verify();
    let verdict = |name: &str| r.decisions.iter().find(|x| x.name == name).unwrap();
    assert_eq!(verdict("bad").decision, Unresolved);
    assert!(verdict("bad").reason.contains("trap"));
    assert_eq!(verdict("ok").decision, AcceptedUnderConditions);
    assert_eq!(verdict("sub").decision, Unresolved);
    assert!(verdict("sub").reason.contains("callee"));
    assert_eq!(r.stats.verified, 1);
}
#[test]
fn compilation_database_and_local_linkage() {
    let t = Fixture::new("db");
    t.set("part one.c","static unsigned local(unsigned x){return x*K;} unsigned left(unsigned x){return local(x);}");
    t.set("two.c","static unsigned local(unsigned x){return x+K;} unsigned right(unsigned x){return local(x);}");
    t.set("compile_commands.json",r#"[{"directory":".","file":"part one.c","arguments":["gcc","-DK=2u","-c","part one.c","-o","lost.o"]},{"directory":".","file":"two.c","command":"clang -DK=5u -c two.c"}]"#);
    let r = t.verify();
    assert_eq!((r.stats.functions, r.stats.verified), (4, 4));
    assert!(!t.0.join("lost.o").exists());
    let ids: Vec<_> = r
        .decisions
        .iter()
        .filter(|d| d.name == "local")
        .map(|d| &d.id)
        .collect();
    assert_ne!(ids[0], ids[1]);
}
#[test]
fn owned_reduction_requires_a_closed_lifetime() {
    let t = Fixture::new("reduction");
    let c = include_str!("../../../examples/buffer/fold.c")
        .replace("digest", "combine")
        .replace("data", "slots")
        .replace("+=", "^=");
    t.set("ok.c", &c);
    t.set(
        "escaped.c",
        &format!(
            "unsigned *leak;\n{}",
            c.replace("combine", "escaped")
                .replace("free(slots);", "leak=slots;")
        ),
    );
    t.set(
        "wrong.c",
        &c.replace("combine", "stride").replace("j++", "j+=2"),
    );
    let r = t.verify();
    assert_eq!(
        (r.stats.verified, r.stats.eligible, r.stats.functions),
        (1, 1, 3)
    );
    assert!(r
        .decisions
        .iter()
        .any(|d| d.name == "combine" && d.representation.as_ref().unwrap().contains("Vec")));
}

#[test]
fn control_flow_and_counted_loops() {
    let t = Fixture::new("loop");
    t.set(
        "x.c",
        r#"
        enum { SET=8 };
        unsigned fold(unsigned x) {
            for(unsigned i=0; i<8; i++){
                if(i==3u) continue;
                x=(x<<1) ^ i;
                if(x==SET) break;
            }
            return x;
        }
        unsigned odd(unsigned x) {
            for(unsigned i=0; i<8; i++){x+=i; i++;}
            return x;
        }
    "#,
    );
    let r = t.verify();
    assert_eq!(r.decisions[0].decision, AcceptedUnderConditions);
    assert_eq!(r.decisions[1].decision, Unsupported);
}

#[test]
fn project_only_direct_reads_of_opaque_records() {
    let t = Fixture::new("projection");
    t.set(
        "x.c",
        r#"
        typedef struct Stats Stats;
        struct Stats {void *state; unsigned count; unsigned max;};
        unsigned size(const Stats *r){return r->max-r->count;}
        unsigned bump(Stats *r){r->count++;return r->count;}
        int opaque(Stats *r){return r->state!=0;}
        unsigned nested(Stats *r){return ((Stats *)r->state)->count;}
    "#,
    );
    let r = t.verify();
    assert_eq!(r.stats.verified, 1);
    assert!(r.decisions[0]
        .representation
        .as_ref()
        .unwrap()
        .contains("projection"));
    assert!(r
        .decisions
        .iter()
        .skip(1)
        .all(|d| d.decision == Unsupported));
}

#[test]
fn contextual_observer_disagreement_is_not_an_approval() {
    // The C probe includes the source, so this compiler constant changes.
    // Neither a Rust build nor C probe agreement can override that discrepancy.
    let t = Fixture::new("observer");
    t.set("x.c", "int level(void){return __INCLUDE_LEVEL__;}");
    let out = t.cmd(&["verify", "x.c", "--trust", "--json", "-o", "store"]);
    assert!(!out.status.success());
    let r = t.check(&["report", "store"]);
    assert_eq!(r.stats.mismatches, 1);
    assert_eq!(r.decisions[0].decision, Rejected);
    assert!(r.decisions[0]
        .evidence
        .as_ref()
        .unwrap()
        .first_difference
        .is_some());
    assert!(!t
        .0
        .join("store/runs")
        .join(r.revision)
        .join("verified")
        .exists());
}

#[test]
fn moving_a_project_preserves_symbols_and_observation_hashes() {
    let left = Fixture::new("left");
    let right = Fixture::new("right");
    for t in [&left, &right] {
        t.set("value.c","static unsigned inc(unsigned x){return x+1u;} unsigned next(unsigned x){return inc(x);}");
    }
    let a = left.verify();
    let b = right.verify();
    assert_ne!(a.build, b.build);
    for (x, y) in a.decisions.iter().zip(&b.decisions) {
        assert_eq!(x.id, y.id);
        assert_eq!(x.source, y.source);
        assert_eq!(
            x.evidence.as_ref().unwrap().digest_c,
            y.evidence.as_ref().unwrap().digest_c
        );
    }
}
