"""Run the registered tests on separately licensed upstream inputs, Linux x86-64."""
import argparse
from collections import Counter
from hashlib import sha256
import json
from pathlib import Path
import re
import subprocess
import tarfile
from tempfile import TemporaryDirectory
import time

# name -> URL, SHA256, CMake target (or None), target-specific preparation
projects = {
    "json-c": ("https://codeload.github.com/json-c/json-c/tar.gz/refs/tags/json-c-0.18-20240915",
               "3112c1f25d39eca661fe3fc663431e130cc6e2f900c081738317fba49d29e298",
               "json-c", ["-DBUILD_SHARED_LIBS=OFF", "-DBUILD_STATIC_LIBS=ON"]),
    "zlib": ("https://zlib.net/fossils/zlib-1.3.1.tar.gz",
             "9a93b2b7dfdac77ceba5a558a580e74667dd6fede4585b91eefb60f03b72df23", "zlibstatic", []),
    "lz4": ("https://codeload.github.com/lz4/lz4/tar.gz/refs/tags/v1.10.0",
            "537512904744b35e232912055ccf8ec66d768639ff3abe5788d90d792ec5f48b",
            "lz4_static", ["-DBUILD_SHARED_LIBS=OFF", "-DBUILD_STATIC_LIBS=ON"]),
    "png": ("https://codeload.github.com/pnggroup/libpng/tar.gz/refs/tags/v1.6.44",
            "0ef5b633d0c65f780c4fced27ff832998e71478c13b45dfb6e94f23a82f64f7c",
            "png_static", ["-DPNG_SHARED=OFF", "-DPNG_TESTS=OFF", "-DPNG_TOOLS=OFF"]),
    "held": ("https://codeload.github.com/fragglet/c-algorithms/tar.gz/90c1c80a2907cc098308a8cc519c1adef657f82c",
             "e41ee748d3654b1ded2d6d6b70e56ee9da3a42a62b3f7aae94a081b7b8bce0e1", None, []),
    "clapack": ("https://www.netlib.org/clapack/clapack-3.2.1-CMAKE.tgz",
                "0b3f782bc24845d85f36bafbff0f2f1384dc72df730fda4e7924ec1a70baca5a", None,
                ["-DNO_BLAS_WRAP", "-IINCLUDE", "-O0", "-gline-tables-only", "-std=gnu89", "-fcommon"]),
}


def setup(cache, name, temp):
    url, digest, target, options = projects[name]
    archive = cache / (name + ".tgz")
    if not archive.exists():
        subprocess.run(["curl", "-fLSs", "--max-time", "120", url, "-o", archive], check=True)
    if sha256(archive.read_bytes()).hexdigest() != digest:
        raise ValueError(f"wrong digest for {name}")
    with tarfile.open(archive) as tar:
        members = [m for m in tar if name != "clapack" or
                   any(part in m.name for part in ["/BLAS/SRC/", "/INCLUDE/"])]
        tar.extractall(temp, members=members, filter="data")
    src, = list(temp.iterdir())
    if target:
        source = src / "build/cmake" if name == "lz4" else src
        build = temp / "cmake"
        subprocess.run(["cmake", "-S", source, "-B", build, "-G", "Unix Makefiles",
                        "-DCMAKE_C_COMPILER=clang", "-DCMAKE_EXPORT_COMPILE_COMMANDS=ON",
                        *options], check=True)
        subprocess.run(["cmake", "--build", build, "--target", target, "-j2"], check=True)
        data = json.loads((build / "compile_commands.json").read_text())
        selected = [x for x in data if f"CMakeFiles/{target}.dir/" in x["command"]]
        assert selected
        (src / "target.json").write_text(json.dumps(selected))
        config = {"database": "target.json"}
        count = len(selected)
    else:
        files = sorted(str(p.relative_to(src)) for p in src.glob(
            "src/*.c" if name == "held" else "BLAS/SRC/*.c"))
        assert files
        config = {"sources": files, "flags": options}
        count = len(files)
    (src / "portc.json").write_text(json.dumps(config))
    return src, count


def evaluate(args, name, dirpath):
    temp = Path(dirpath)
    src, count = setup(args.cache, name, temp)
    store = temp / "evidence"
    start = time.monotonic()
    job = subprocess.run([args.binary.resolve(), "verify", src, "--trust", "-j", "2",
                          "--json", "-o", store], capture_output=True, text=True)
    record = {"project": name, "selected_files": count, "application_exit": job.returncode,
              "seconds": round(time.monotonic() - start, 3)}
    if not job.stdout.strip():
        record["error"] = job.stderr.replace(dirpath, "<trial>")[:1200]
        return record
    report = json.loads(job.stdout)
    record["stats"] = report["stats"]
    rows = report["decisions"]
    record["decisions"] = dict(Counter(x["decision"] for x in rows))
    record["reasons"] = dict(Counter(re.sub(r'0x[0-9a-f]+', '<id>',
        x["reason"].splitlines()[0].split(";")[0].replace(dirpath,"<trial>")) for x in rows))
    record["holds"] = [dict(name=x["name"], file=Path(x["file"]).name, line=x["line"],
                       reason=x["reason"].splitlines()[0].replace(dirpath, "<trial>")[:200])
                       for x in rows if x["decision"]=="unresolved"]
    record["evidence"] = [dict(name=x["name"], file=Path(x["file"]).name, line=x["line"],
                          decision=x["decision"], representation=x["representation"],
                          cases=x["evidence"]["cases"], c=x["evidence"]["digest_c"],
                          rust=x["evidence"]["digest_rust"], counterexample=x["evidence"]["first_difference"])
                          for x in rows if x["evidence"]]
    record["files_with_verified_bodies"] = len({x["file"] for x in rows
                                               if x["decision"]=="accepted_under_conditions"})
    record["tools"] = report["toolchain"].splitlines()[0]
    return record


if __name__ == "__main__":
    p = argparse.ArgumentParser()
    p.add_argument("binary", type=Path)
    p.add_argument("cache", type=Path)
    p.add_argument("output", type=Path)
    p.add_argument("--projects", nargs="+", choices=projects, default=list(projects))
    args = p.parse_args()
    args.cache.mkdir(parents=True, exist_ok=True)
    args.output.mkdir(parents=True, exist_ok=True)
    errors = []
    for name in args.projects:
        with TemporaryDirectory() as temp:
            try:
                result = evaluate(args, name, temp)
            except subprocess.CalledProcessError as error:
                result = {"project": name, "setup_error": f"{error.cmd[0]} exited {error.returncode}"}
            (args.output / (name + ".json")).write_text(json.dumps(result, indent=2)+"\n")
            print(name, result.get("stats", result), flush=True)
            if result.get("application_exit") != 0:
                errors.append(name)
    if errors:
        raise SystemExit("Review failures in " + ", ".join(errors))
