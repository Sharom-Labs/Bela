# /// script
# requires-python = ">=3.12"
# dependencies = ["psutil>=7,<8", "sympy==1.14.0", "python-flint"]
# ///
"""Measure false acceptance in the production ODE replay verdicts."""

import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[2]))
sys.path.insert(0, str(Path(__file__).resolve().parents[1]))

import argparse
import json
from collections import Counter, defaultdict

import slots

from just.benchmarks.cas_suite.ode_mutations import SAMPLE_COUNT, cases, verdict


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--count", type=int, default=SAMPLE_COUNT)
    args = parser.parse_args()
    import sympy

    totals = defaultdict(lambda: {"controls": Counter(), "mutants": Counter()})
    with slots.allot(1, label="ODE verifier mutation audit"):
        for k in range(1, args.count + 1):
            for kind, ode, func, ics, control, mutant in cases(k, sympy):
                for name, answer in (("controls", control), ("mutants", mutant)):
                    try:
                        status = verdict(ode, func, ics, answer, sympy, seed=k)
                    except Exception as exc:  # noqa: BLE001 -- replay worker error boundary
                        status = f"error:{type(exc).__name__}"
                    totals[kind][name][status] += 1
    print(json.dumps(totals, indent=2, sort_keys=True))


if __name__ == "__main__":
    main()
