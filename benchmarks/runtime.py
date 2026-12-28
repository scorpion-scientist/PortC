"""Optimized scalar throughput in a native caller and a generated private Rust caller."""
from pathlib import Path
from statistics import median
from subprocess import check_call, check_output
from tempfile import TemporaryDirectory
import argparse
import json
import time

root = Path(__file__).resolve().parents[1]
ap = argparse.ArgumentParser()
ap.add_argument("binary", type=Path)
ap.add_argument("output", type=Path)
args = ap.parse_args()
with TemporaryDirectory() as temp:
    d = Path(temp)
    store = d / "store"
    report = json.loads(check_output([args.binary.resolve(), "verify", root / "examples/records",
                                      "--trust", "--json", "-o", store]))
    assert next(x for x in report["decisions"] if x["name"] == "scale")["decision"] == "accepted_under_conditions"
    lib = store / "runs" / report["revision"] / "verified/src/lib.rs"
    original = next(p for p in (root / "examples/records").glob("*.c") if "unsigned scale(" in p.read_text())
    (d / "main.c").write_text(r"""
#include <stdio.h>
unsigned scale(unsigned);
int main(void) {
    unsigned x=23;
    for(unsigned i=0; i<20000000; i++) x=scale(x^i)+i;
    printf("%u\n",x);
    return 0;
}""")
    (d / "main.rs").write_text(r"""
fn main() {
    let mut x=23u32;
    for i in 0..20000000u32 {
        x=reconstructed::api_scale(x^i).wrapping_add(i);
    }
    println!("{x}");
}""")
    check_call(["clang", "-O3", "-std=c11", original, "main.c", "-o", "c"], cwd=d)
    check_call(["rustc", "--edition=2021", "--crate-type=lib", "--crate-name=reconstructed",
                "-O", lib, "-o", "libreconstructed.rlib"], cwd=d)
    check_call(["rustc", "--edition=2021", "-O", "main.rs", "--extern",
                "reconstructed=libreconstructed.rlib", "-o", "rust"], cwd=d)
    outputs = set()
    times = {"c": [], "rust": []}
    for trial in range(10):
        for key in (["c", "rust"] if trial % 2 == 0 else ["rust","c"]):
            start = time.monotonic_ns()
            result = check_output([d / key])
            elapsed = (time.monotonic_ns()-start)/1e6
            outputs.add(result)
            if trial:
                times[key].append(round(elapsed, 4))
    assert len(outputs) == 1
    results = dict(iterations=20000000, value=int(outputs.pop()), elapsed_ms=times,
                   c_median_ms=median(times["c"]), rust_median_ms=median(times["rust"]),
                   rust_over_c=median(times["rust"])/median(times["c"]))
    args.output.write_text(json.dumps(results, indent=2)+"\n")
    print(results)
