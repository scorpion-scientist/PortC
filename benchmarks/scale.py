"""Generate a fan-out project. No downloaded code or project-specific PortC rules."""
from pathlib import Path
import argparse
import hashlib
import json
import os
import resource
import subprocess
import tempfile
import time


def exercise(binary, source, store, mode, workers, label, clean=False):
    command = [binary, mode, source, "-o", store, "-j", str(workers), "--json"]
    if mode == "verify":
        command.append("--trust")
    if clean:
        command.append("--clean")
    start = time.monotonic()
    before = resource.getrusage(resource.RUSAGE_CHILDREN)
    result = json.loads(subprocess.check_output(command))
    end = resource.getrusage(resource.RUSAGE_CHILDREN)
    wall = time.monotonic() - start
    snapshot = store / "runs" / result["revision"]
    lib = snapshot / ("verified" if mode == "verify" else "candidate") / "src/lib.rs"
    decisions = [(x["name"], x["decision"], (x["evidence"] or {}).get("digest_c"),
                  (x["evidence"] or {}).get("digest_rust")) for x in result["decisions"]]
    row = dict(label=label, mode=mode, **result["stats"], elapsed_s=round(wall, 3),
               cpu_s=round(end.ru_utime-before.ru_utime+end.ru_stime-before.ru_stime, 3),
               voluntary_switches=end.ru_nvcsw-before.ru_nvcsw,
               involuntary_switches=end.ru_nivcsw-before.ru_nivcsw,
               decisions_sha256=hashlib.sha256(json.dumps(decisions).encode()).hexdigest(),
               rust_sha256=hashlib.sha256(lib.read_bytes()).hexdigest() if lib.is_file() else None)
    print(json.dumps(row), flush=True)
    return row


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("binary", type=Path)
    ap.add_argument("count", type=int)
    ap.add_argument("output", type=Path)
    ap.add_argument("--mode", choices=["analyze", "translate", "verify"], default="verify")
    ap.add_argument("--workers", type=int, nargs="+", default=[2])
    ap.add_argument("--incremental", action="store_true")
    args = ap.parse_args()
    assert args.count >= 2
    rows = []
    args.output.parent.mkdir(parents=True, exist_ok=True)
    binary = args.binary.resolve()
    with tempfile.TemporaryDirectory() as folder:
        src = Path(folder) / "c"
        src.mkdir()
        (src / "shared.h").write_text("unsigned common(unsigned x);\n")
        (src / "base.c").write_text('#include "shared.h"\nunsigned common(unsigned x){return x*3u;}\n')

        def leaf(i, delta):
            (src / f"part_{i}.c").write_text(
                '#include "shared.h"\n' +
                f'unsigned part_{i}(unsigned v){{return common(v)+{i+delta}u;}}\n')

        for i in range(1, args.count):
            leaf(i, 0)

        for n in args.workers:
            with tempfile.TemporaryDirectory() as out:
                def record(label, clean=False):
                    row = exercise(binary, src, Path(out), args.mode, n, label, clean)
                    rows.append(row)
                    args.output.write_text(json.dumps(rows, indent=2) + "\n")
                    assert row["functions"] == row["eligible"] == args.count
                    if args.mode == "verify":
                        assert row["verified"] == args.count
                    return row
                cold = record("cold")
                assert cold["decisions_sha256"] == rows[0]["decisions_sha256"]
                assert cold["rust_sha256"] == rows[0]["rust_sha256"]
                if args.incremental:
                    warm = record("warm")
                    assert warm["cache_hits"] == args.count
                    leaf(1, 91)
                    changed = record("edit-leaf")
                    assert changed["cache_hits"] == args.count - 1
                    fresh = record("clean-after-edit", True)
                    for key in ["rust_sha256", "decisions_sha256"]:
                        assert changed[key] == fresh[key]
                    leaf(1, 0)


if __name__ == "__main__":
    main()
