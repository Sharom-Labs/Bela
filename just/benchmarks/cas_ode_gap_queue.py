# /// script
# requires-python = ">=3.12"
# dependencies = ["psutil>=7,<8", "mpmath>=1.1.0,<1.4"]
# ///
"""Rank outstanding commercial-return misses in a fixed paired ODE prefix."""

import argparse
import json
import sys
from collections import defaultdict
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[2]))
from just.benchmarks.cas_ode_class_delta import COMMERCIAL, evidence, panel, rows
from just.benchmarks.cas_suite.ode_corpus import load
from just.benchmarks.cas_suite.ode_sample import paired


def queue(pairs, recovered):
    groups = defaultdict(list)
    for i, p in pairs.items():
        r = p["sympy_bela"]
        if (
            i not in recovered
            and not r["solve"].get("returned")
            and any(r["published"][e] == "\x13" for e in COMMERCIAL)
        ):
            groups[r["class"]].append(i)
    return [
        {"class": k, "count": len(v), "ids": sorted(v)}
        for k, v in sorted(groups.items(), key=lambda item: (-len(item[1]), item[0]))
    ]


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("prefix", type=Path)
    parser.add_argument("--native", nargs="*", type=Path, default=[])
    parser.add_argument("--parser", nargs="*", type=Path, default=[])
    args = parser.parse_args()
    corpus = {r["id"]: r for r in load()}
    pairs, _, sha = paired(args.prefix, corpus)
    recovered = set()
    for p in args.native:
        modes, _ = panel(p, sha)
        if not modes["native"].keys() <= pairs.keys():
            raise ValueError(f"unmatched native panel: {p}")
        recovered.update(
            i
            for i, r in modes["native"].items()
            if evidence(r) not in {"no_return", "wrong_exact", "wrong_jet"}
        )
    for p in args.parser:
        for r in rows(p):
            if r["engine"] != "sympy_bela":
                continue
            i = r["id"]
            baseline = pairs[i]["sympy_bela"]
            if (
                r["source_sha256"] != baseline["source_sha256"]
                or baseline["solve"].get("error_phase") != "parse"
            ):
                raise ValueError(f"unmatched parser row {i}: {p}")
            if evidence(r) not in {"no_return", "wrong_exact", "wrong_jet"}:
                recovered.add(i)
    print(json.dumps(queue(pairs, recovered), indent=2))


if __name__ == "__main__":
    main()
