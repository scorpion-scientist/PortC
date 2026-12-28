"""Compare two independent releases or relocated runs, excluding paths and timing."""
import argparse
import json
from pathlib import Path


def compare(left, right):
    first = {x.name for x in left.glob("*.json")}
    assert first and first == {x.name for x in right.glob("*.json")}
    summary = {}
    for name in sorted(first):
        a, b = [json.loads((root / name).read_text()) for root in (left, right)]
        assert a["application_exit"] == b["application_exit"] == 0, name
        for field in ("discovered","functions","eligible","emitted","compiled","verified",
                      "comparisons","mismatches","remaining_c","manual","unsafe_bodies"):
            assert a["stats"][field] == b["stats"][field], (name,field)
        assert a["decisions"] == b["decisions"], name
        assert a["evidence"] == b["evidence"], name
        assert all(x["c"] == x["rust"] for x in a["evidence"]), name
        summary[name] = dict(verified=a["stats"]["verified"], comparisons=a["stats"]["comparisons"],
                             decisions=a["decisions"], elapsed_s=[a["seconds"], b["seconds"]])
    return summary


if __name__ == "__main__":
    ap = argparse.ArgumentParser()
    ap.add_argument("first", type=Path)
    ap.add_argument("second", type=Path)
    options = ap.parse_args()
    print(json.dumps(compare(options.first,options.second),indent=2))
