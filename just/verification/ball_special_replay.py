# /// script
# requires-python = ">=3.12"
# ///
"""Compare the original unsupported-function subset, with matched input IDs."""

import argparse
import json
from collections import Counter
from pathlib import Path


def load(path):
    return [json.loads(line) for line in path.read_text(encoding="utf-8").splitlines()]


def identity(row):
    return tuple(row.get(k) for k in ("origin", "source", "desc", "variable"))


def main(original, replay):
    transitions = Counter()
    heads = Counter()
    for op in ("factor", "integrate"):
        initial = [
            r
            for r in load(original / f"{op}.jsonl")
            if r.get("reason") == "unsupported function for certified evaluation"
        ]
        before = load(replay / f"before-{op}.jsonl")
        after = load(replay / f"after-{op}.jsonl")
        assert (
            list(map(identity, initial))
            == list(map(identity, before))
            == list(map(identity, after))
        )
        delta = Counter(
            (a["kind"], b["kind"]) for a, b in zip(before, after, strict=True)
        )
        transitions.update(delta)
        print(op, len(initial), dict(delta))
        print(
            "remaining",
            Counter(r.get("reason") for r in after if r["kind"] == "unknown"),
        )
        for a, b in zip(before, after, strict=True):
            heads.update(a.get("heads", []))
            for row in (a, b):
                if row["kind"] == "refuted":
                    print("REFUTED", op, json.dumps(row))
    print("total", dict(transitions))
    print("function incidence (non-exclusive, before)", heads.most_common())


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("original", type=Path)
    parser.add_argument("replay", type=Path)
    args = parser.parse_args()
    main(args.original, args.replay)
