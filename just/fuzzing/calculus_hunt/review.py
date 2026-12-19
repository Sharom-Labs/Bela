# /// script
# requires-python = ">=3.12"
# dependencies = ["sympy==1.14.0", "python-flint==0.9.0", "sympy_bela"]
# ///
"""Validate paired campaign ledgers and summarize exact, point and refusal verdicts."""

import argparse
import json
from collections import Counter, defaultdict
from pathlib import Path

from run import OPS


def rows(path):
    return [json.loads(line) for line in path.read_text().splitlines()]


def verdict(row, engine):
    return row.get(engine, {}).get("verdict", "timeout")


def compare(before, after):
    hits = Counter()
    variant_inputs = defaultdict(set)
    for a, b in zip(before, after, strict=True):
        c = a["case"]
        if c != b["case"]:
            raise ValueError(f"paired descriptor mismatch: {c}")
        if verdict(a, "sympy_bela") == "wrong" and verdict(b, "sympy_bela") in {
            "exact",
            "enclosed",
        }:
            hits[c["shape"]] += 1
            variant_inputs[c["shape"]].add(c["text"])
    return {
        "hits": dict(hits),
        "distinct": {k: len(v) for k, v in variant_inputs.items()},
    }


def summary(records):
    by_op = defaultdict(Counter)
    disagreements = defaultdict(Counter)
    for row in records:
        c = row["case"]
        r, s = verdict(row, "sympy_bela"), verdict(row, "sympy")
        by_op[c["op"]][f"{r}|{s}"] += 1
        if r in ("wrong", "unresolved", "declined", "exception", "timeout") or s in (
            "wrong",
            "unresolved",
            "declined",
            "exception",
            "timeout",
        ):
            disagreements[c["shape"]][f"{c['op']}:{r}|{s}"] += 1
    return {"op": {k: by_op[k] for k in OPS}, "adjudication": disagreements}


def main():
    p = argparse.ArgumentParser()
    p.add_argument("before", type=Path)
    p.add_argument("after", type=Path, nargs="?")
    args = p.parse_args()
    before = rows(args.before)
    data = summary(before)
    if args.after:
        after = rows(args.after)
        data = {
            "rollback": data,
            "fixed": summary(after),
            "counterfactual": compare(before, after),
        }
    print(json.dumps(data, indent=2))


if __name__ == "__main__":
    main()
