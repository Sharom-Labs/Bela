"""Plan §4 experiment: can SymPy's forms be produced from bela's canonical forms?

bela doesn't apply some of SymPy's automatic rewrites (such as distributing
numbers over sums), so that sharing survives. The plan is for a later
compatibility layer to produce SymPy's exact forms when Python inspects an
expression. This checks the premise: for random expressions built the same way
in both libraries, how often does re-evaluating the bela result in SymPy
(``to_sympy(e, evaluate=True)``) give exactly SymPy's own result?

Usage: uv run bench/compat_experiment.py [--cases N] [--depth D]
"""

from __future__ import annotations

import argparse
import random
import sys
from collections import Counter
from pathlib import Path

import sympy
import sympy_bela.sympy as s
from sympy_bela._sympy import to_sympy as _to_package

sys.path.insert(0, str(Path(__file__).parent.parent / "tests" / "py" / "support"))
from sympy_interop import evaluate, random_program


def main() -> None:
    ap = argparse.ArgumentParser(description=__doc__)
    ap.add_argument("--cases", type=int, default=2000)
    ap.add_argument("--depth", type=int, default=4)
    ap.add_argument("--show", type=int, default=8, help="mismatches to print")
    args = ap.parse_args()

    rng = random.Random(1)
    results: Counter[str] = Counter()
    shown = 0
    for _ in range(args.cases):
        prog = random_program(rng, args.depth)
        ours, theirs = evaluate(prog, s), evaluate(prog, sympy)
        once = _to_package(ours, evaluate=True)
        if once == theirs:
            results["equal after one re-evaluation"] += 1
            continue
        # A second pass catches rewrites that only fire on already-evaluated args.
        twice = sympy.sympify(str(once))
        if twice == theirs:
            results["equal after re-parsing"] += 1
            continue
        if sympy.simplify(once - theirs) == 0:
            results["equivalent, different form"] += 1
            if shown < args.show:
                print(f"  form differs:\n    sympy_bela -> {once}\n    sympy -> {theirs}")
                shown += 1
        else:
            results["NOT EQUIVALENT"] += 1
            print(f"  NOT EQUIVALENT:\n    sympy_bela -> {once}\n    sympy -> {theirs}")
    print(f"\n{args.cases} random expressions, depth {args.depth}:")
    for k, v in results.most_common():
        print(f"  {k:32} {v:6}  ({100 * v / args.cases:.1f}%)")


if __name__ == "__main__":
    main()
