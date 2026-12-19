# /// script
# requires-python = ">=3.12"
# dependencies = []
# ///
"""Replay summary: keep refutations, abstentions and byte parity separate."""

import argparse
import json
from collections import Counter
from pathlib import Path


def rows(directory, name):
    return [
        json.loads(l) for l in (directory / f"{name}.jsonl").read_text().splitlines()
    ]


def family(c):
    if c["tag"]:
        return c["tag"]
    if c["source"].startswith("log(") and c["fact"] == "finite":
        return "log-zero"
    return ""


def observation(v):
    return ("success", v["value"]) if "value" in v else (v["status"], v["detail"])


def main():
    p = argparse.ArgumentParser()
    p.add_argument("directory", type=Path)
    p.add_argument("--before", default="trial2", help="base hard replay basename")
    p.add_argument("--baseline-before", default="base-baseline")
    p.add_argument("--fixed-prefix", default="parity")

    a = p.parse_args()
    print(
        "historical controls:",
        [
            (r["case"]["tag"], r["sympy_bela"]["status"])
            for r in rows(a.directory, "history-controls")
        ],
    )
    for stream in ("baseline", "hard"):
        before, after = (
            rows(a.directory, f"{version}-{stream}")
            for version in ("history", a.fixed_prefix)
        )
        assert [r["case"] for r in before] == [r["case"] for r in after]
        cases = set()
        hits = Counter()
        for h, f in zip(before, after, strict=True):
            sig = family(h["case"])
            if (
                sig in ("infinite-sign", "coth-cut", "log-zero")
                and h["sympy_bela"]["status"] == "wrong"
                and f["sympy_bela"]["status"] in ("exact", "none")
            ):
                hits[sig] += 1
                cases.add(json.dumps(h["case"], sort_keys=True))
        print(stream, "recall:", dict(hits), len(cases), "distinct")
        for name in ("sympy_bela", "sympy", "dialect"):
            print(stream, name, dict(Counter(r[name]["status"] for r in after)))
        print(
            stream,
            "native/alias byte differences:",
            sum(observation(r["sympy_bela"]) != observation(r["dialect"]) for r in after),
        )
        print(
            stream,
            "upstream/alias byte differences:",
            dict(
                Counter(
                    (r["sympy"]["status"], r["dialect"]["status"])
                    for r in after
                    if observation(r["sympy"]) != observation(r["dialect"])
                )
            ),
        )
        for r in after:
            if r["sympy_bela"]["status"] == "wrong":
                print("UNFIXED", r["case"], r["sympy_bela"])
    for stream, original in (("baseline", a.baseline_before), ("hard", a.before)):
        if not (a.directory / f"{original}.jsonl").exists():
            continue
        before = rows(a.directory, original)
        after = rows(a.directory, f"{a.fixed_prefix}-{stream}")
        assert [r["case"] for r in before] == [r["case"] for r in after]
        differences = Counter(
            (h["dialect"]["status"], f["dialect"]["status"])
            for h, f in zip(before, after, strict=True)
            if observation(h["dialect"]) != observation(f["dialect"])
        )
        print(stream, "base/fixed alias byte differences:", dict(differences))


if __name__ == "__main__":
    main()
