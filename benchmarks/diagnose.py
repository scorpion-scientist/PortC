"""Replay isolated, trapping libpng drivers with GCC's independent UBSan runtime."""
from external import setup
import subprocess
from pathlib import Path
import json
import tempfile
import sys
import re


def run(binary, cache, output):
    with tempfile.TemporaryDirectory() as folder:
        tmp = Path(folder)
        src, _ = setup(cache, "png", tmp)
        store = tmp / "store"
        r = json.loads(subprocess.check_output([binary.resolve(), "verify", src, "-o", store,
                                                "--trust", "--json"]))
        snapshot = store / "runs" / r["revision"]
        rows = []
        for d in r["decisions"]:
            if d["decision"] != "unresolved" or "trap" not in d["reason"]:
                continue
            flags = next(c["flags"] for c in r["commands"] if c["file"] == d["file"])
            for driver in (snapshot / "checks").glob("*/oracle.c"):
                code = driver.read_text()
                if code.count("pc_result=") != 1 or "pc_result=" + d["name"] + "(" not in code:
                    continue
                exe = tmp / "diagnose"
                subprocess.run(["gcc", *flags, "-Wno-error", "-ffunction-sections", "-fdata-sections",
                                "-Wl,--gc-sections", "-fsanitize=undefined", "-fno-sanitize-recover=all",
                                driver, "-lm", "-o", exe], cwd=tmp / "cmake", check=True)
                job = subprocess.run(["stdbuf", "-o0", exe], cwd=tmp, capture_output=True, text=True)
                rows.append(dict(function=d["name"], source=Path(d["file"]).name, line=d["line"],
                                 last_row=job.stdout.splitlines()[-1], gcc_exit=job.returncode,
                                 diagnostic=job.stderr.replace(folder, "<trial>")[:400]))
        output.write_text(json.dumps(rows, indent=2) + "\n")
        print(rows)


if __name__ == "__main__":
    run(*(Path(x) for x in sys.argv[1:]))
