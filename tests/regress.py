"""Check public examples, deliberate behavioral corruptions and the LLVM recorder."""
import argparse
import json
import shutil
import subprocess as sp
from pathlib import Path
from tempfile import TemporaryDirectory

ROOT = Path(__file__).resolve().parents[1]
EXAMPLES = ROOT / "examples"


def invoke(binary, source, store, mode, fail=False):
    args = [binary, mode, source, "-o", store, "--json", "--trust", "-j", "2"]
    if mode == "migrate":
        args.extend(["--verify", "--trace"])
    job = sp.run(args, capture_output=True, text=True)
    if fail:
        assert job.returncode != 0 and not (store / "CURRENT").exists(), job.stdout
        return job.stderr
    assert job.returncode == 0, job.stderr
    result = json.loads(job.stdout)
    return result, store / "runs" / result["revision"]


def behavior(record, program):
    result = sp.run([program], capture_output=True)
    assert result.returncode == record["status"]
    assert result.stdout == bytes(record["stdout"])
    assert result.stderr == bytes(record["stderr"])


def validate_mutant(revision, evidence, temp):
    # Replay the exact generated observer with one deliberate wrong arithmetic instruction.
    lib = (revision / "verified/src/lib.rs").read_text()
    assert ".wrapping_mul(" in lib
    check = revision / evidence["test"]
    rows = {}
    for variant, text in [("control", lib), ("mutated", lib.replace(".wrapping_mul(", ".wrapping_add(", 1))]:
        private = temp / ("lib" + variant + ".rlib")
        code = temp / "body.rs"
        code.write_text(text)
        sp.run(["rustc", "--edition=2021", "--crate-name=reconstructed", "--crate-type=lib",
                code, "-o", private], check=True)
        runner = temp / "runner"
        sp.run(["rustc", "--edition=2021", check / "probe.rs", "--extern",
                f"reconstructed={private}", "-o", runner], check=True)
        output = sp.check_output([runner]).splitlines()
        expected = (check / "expected").read_bytes().splitlines()
        rows[variant] = sum(a != b for a, b in zip(output, expected, strict=True))
    assert rows["control"] == 0 and rows["mutated"] > 0
    return {"observed_rows": len(expected), "differing_rows": rows}


def graph_controls(temp, baseline):
    source = (EXAMPLES / "graph/main.c").read_text()
    variants = {
        "reference": source,
        "split_identity": source.replace("p[2]->right = p[3];",
            "Point copy = *p[3]; p[2]->right = &copy;"),
        "redirect_cycle": source.replace("p[3]->left = p[0];", "p[3]->left = p[2];"),
        "early_write": source.replace("int code = -1;", "int code = -1; *seen = 0;"),
    }
    expected = []
    for value in (0, 100, (1 << 32)-1):
        expected.append(f"{value},0,0,{value},1,1")
        for fail in range(1, 5):
            expected.append(f"{value},{fail},-1,17,8,9")
    assert expected == baseline.read_text().splitlines()
    results = {}
    for name, text in variants.items():
        path = temp / "case.c"
        path.write_text(text)
        outputs = []
        for cc, opt in [("clang","-O0"),("gcc","-O2")]:
            exe = temp / "case"
            sp.run([cc, opt, "-std=c11", path, "-o", exe], check=True)
            outputs.append(sp.check_output([exe], text=True).splitlines())
        assert outputs[0] == outputs[1]
        results[name] = sum(a != b for a, b in zip(outputs[0], expected, strict=True))
    assert list(results.values()) == [0, 3, 3, 12], results
    return {"observed_rows": len(expected), "differing_rows": results}


def evaluate(binary, temp):
    results = {}
    for name in ["records", "standalone", "buffer", "graph", "queue", "lifetime"]:
        mode = {"graph": "trace", "queue": "migrate", "lifetime": "trace"}.get(name, "verify")
        report, revision = invoke(binary, EXAMPLES / name, temp / name, mode)
        stats = report["stats"]
        trace = report["traces"]
        results[name] = {"stats": stats, "traces": trace, "decisions": [
            dict(name=e["name"], decision=e["decision"], representation=e["representation"],
                 comparisons=(e["evidence"] or {}).get("cases", 0),
                 digest_c=(e["evidence"] or {}).get("digest_c"),
                 digest_rust=(e["evidence"] or {}).get("digest_rust"))
            for e in report["decisions"]]}
        assert all(t["neutral"] and t["reference_replayed"] and t["dropped"] == 0 and
                   t["live_heaps"] == t["unknown_release"] == 0 and not t["approval"] for t in trace)
        if name == "records":
            assert stats["verified"] == 9 and stats["manual"] == 1
            evidence = next(e["evidence"] for e in report["decisions"] if e["name"] == "scale")
            results["generated_mutant"] = validate_mutant(revision, evidence, temp)
        if name == "standalone":
            assert stats["verified_program"] and stats["verified"] == stats["functions"] == 3
            project = temp / "copy"
            shutil.copytree(revision / "verified", project)
            target = temp / "cargo"
            sp.run(["cargo","build","--offline","--manifest-path",project/"Cargo.toml",
                    "--target-dir",target], check=True)
            record = json.loads((revision / "process/native.json").read_text())
            assert record["status"] == 12 and bytes(record["stdout"]) == b"above limit\ncomplete\n"
            behavior(record, target / "debug/reconstructed")
        if name == "buffer":
            assert stats["verified"] == 1 and "try_reserve_exact" in (revision / "verified/src/lib.rs").read_text()
        if name == "graph":
            assert trace[0]["cycle_seen"] and trace[0]["multiple_parents_seen"]
            results["graph_controls"] = graph_controls(temp, revision / "trace/0/stdout")
        if name == "queue":
            assert [t["denied_ordinal"] for t in trace] == [None,1,2,3]
            assert [t["heap_epochs"] for t in trace] == [3,0,1,2]
            assert [t["status"] for t in trace] == [0,2,2,2]
            objs = json.loads((revision / "trace/0/objects.json").read_text())
            decisions = [o["ownership"] for o in objs if o["kind"] == "heap"]
            assert len(decisions) == 3
            for row in decisions:
                assert {x["policy"] for x in row if x["result"] == "consistent_on_trace"} == {
                    "return_transfer", "delegated_release"}
            results[name]["example_policies"] = decisions[0]
        if name == "lifetime":
            assert [t["heap_epochs"] for t in trace] == [2,1]
            assert trace[0]["resize_success"] == 1 and trace[1]["resize_denied"] == 1
            assert all(t["static_retention"] for t in trace)
            assert (revision / "trace/1/stdout").read_text() == "denied 1 97\n"
    thin = temp / "subset"
    shutil.copytree(EXAMPLES / "graph", thin)
    (thin / "portc.json").write_text('{"thin":true,"roots":["explore"]}')
    limited, run = invoke(binary, thin, temp / "select", "trace")
    assert limited["traces"][0]["events"] < results["graph"]["traces"][0]["events"]
    assert limited["traces"][0]["cycle_seen"]
    assert all(json.loads(x)["fn"] != "main" for x in (run / "trace/0/events.jsonl").read_text().splitlines())
    results["targeted"] = limited["traces"]
    # Replay bounded storage loss and observable file effects independently.
    large = temp / "limit.c"
    large.write_text("int main(void){volatile unsigned i;for(i=0;i<70000;i++){}return 0;}")
    msg = invoke(binary, large, temp / "overflow", "trace", fail=True)
    assert "trace lost" in msg, msg
    results["loss_detected"] = True
    files = temp / "file.c"
    files.write_text('#include <stdio.h>\nint main(void){FILE *f=fopen("output","w");'
                     'if(!f)return 2; fputs("value",f);return fclose(f);}')
    effects, _ = invoke(binary, files, temp / "effects", "trace")
    assert list(effects["traces"][0]["files"]) == ["output"]
    results["file_effects"] = effects["traces"]
    return results


if __name__ == "__main__":
    ap = argparse.ArgumentParser()
    ap.add_argument("binary", type=Path)
    ap.add_argument("--record", type=Path)
    args = ap.parse_args()
    with TemporaryDirectory() as tmp:
        findings = evaluate(args.binary.resolve(), Path(tmp))
    if args.record:
        args.record.write_text(json.dumps(findings, indent=2) + "\n")
    print("Example checks and negative controls passed")
