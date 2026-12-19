"""Measure how often bela builds exactly SymPy's expression.

Each case builds the same random expression in both libraries and compares
the structure, argument order included (see ``tests/py/support/sympy_exact.py``).
Cases where SymPy itself takes longer than the timeout are skipped.

Usage: uv run bench/exact_fuzz.py [--cases N] [--depth D] [--seed S]
                                  [--constants] [--floats] [--show K]
"""

from __future__ import annotations

import argparse
import random
import re
import signal
import sys
from collections import Counter
from pathlib import Path

import sympy
import sympy_bela as _native_root
import sympy_bela.sympy as s
from sympy_bela._engine_tools import post_order

sys.path.insert(0, str(Path(__file__).parent.parent / "tests" / "py" / "support"))
from sympy_exact import COMPLEX_FUNCS, FUNCS, build, exact, program, raw

FACTS = [f for f in _native_root._sympy_bela._fact_names() if f != "commutative"]


def compare_values(e):
    """Constant subexpressions of ``e`` whose value differs from SymPy's
    ``evalf`` (``wrong``), or that only one library can evaluate."""
    import cmath

    out = []
    for n in post_order([e]):
        if not n.is_number or n.is_Atom:
            continue
        try:
            b = complex(exact(n).evalf(20))
        except (TypeError, ValueError, ZeroDivisionError, OverflowError):
            b = None
        try:
            a = complex(n.evalf(20))
        except (TypeError, ValueError, ZeroDivisionError, OverflowError):
            a = None
        if a is None or b is None:
            if (a is None) != (b is None) and not (
                b is not None and not cmath.isfinite(b)
            ):
                out.append(("only sympy" if a is None else "only sympy_bela", n, a, b))
            continue
        if not (cmath.isfinite(a) and cmath.isfinite(b)):
            if cmath.isfinite(a) != cmath.isfinite(b):
                out.append(("wrong", n, a, b))
            continue
        if abs(a - b) > 1e-9 * max(1.0, abs(b)):
            out.append(("wrong", n, a, b))
            continue
        # evalf itself should match SymPy's to the last bit.
        try:
            mine = sympy.srepr(exact(n.evalf(20)))
        except Exception as err:  # noqa: BLE001 - report any failure
            mine = f"error {type(err).__name__}"
        try:
            theirs = sympy.srepr(exact(n).evalf(20))
        except Exception as err:  # noqa: BLE001 - SymPy's own evalf can raise
            theirs = f"error {type(err).__name__}"
        if mine != theirs:
            out.append(("evalf differs", n, mine, theirs))
    return out


def compare_facts(e):
    """Disagreements between bela and SymPy on the facts of each
    subexpression of ``e``: ``wrong`` (both know, and differ),
    ``stronger`` (only bela knows) and ``weaker`` (only SymPy knows)."""
    out = []
    for n in post_order([e]):
        if n.is_Atom and not n.is_Symbol:
            continue
        theirs = exact(n)
        for f in FACTS:
            try:
                b = getattr(theirs, "is_" + f)
            except Exception:  # noqa: BLE001, S112 - SymPy's own handlers can raise
                continue
            try:
                a = getattr(n, "is_" + f)
            except Exception as err:  # noqa: BLE001
                out.append(("sympy_bela error", n, f, repr(err), b))
                continue
            if a == b:
                continue
            kind = (
                "wrong"
                if a is not None and b is not None
                else ("stronger" if b is None else "weaker")
            )
            out.append((kind, n, f, a, b))
    return out


def _undummy(s: str) -> str:
    return re.sub(r"dummy_index=-?\d+", "dummy_index=N", s)


class _Timeout(Exception):
    pass


def _alarm(*_):
    raise _Timeout


def main() -> None:
    ap = argparse.ArgumentParser(
        description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter
    )
    ap.add_argument("--cases", type=int, default=2000)
    ap.add_argument("--depth", type=int, default=4)
    ap.add_argument("--seed", type=int, default=1)
    ap.add_argument("--constants", action="store_true", help="include I, pi and E")
    ap.add_argument("--floats", action="store_true")
    ap.add_argument(
        "--complex", action="store_true", help="include re, im, conjugate, arg, sign"
    )
    ap.add_argument("--expand", action="store_true", help="include expand()")
    ap.add_argument(
        "--assumptions", action="store_true", help="include symbols with assumptions"
    )
    ap.add_argument("--diff", action="store_true", help="include derivatives")
    ap.add_argument("--subs", action="store_true", help="include subs()")
    ap.add_argument("--minmax", action="store_true", help="include Max and Min")
    ap.add_argument("--numeric", action="store_true", help="no symbols, only numbers")
    ap.add_argument(
        "--values",
        action="store_true",
        help="also compare the numeric value of every constant subexpression",
    )
    ap.add_argument(
        "--facts",
        action="store_true",
        help="also compare every assumption fact of every subexpression",
    )
    ap.add_argument(
        "--undefined", action="store_true", help="include undefined functions f, g, h"
    )
    ap.add_argument("--show", type=int, default=10, help="mismatches to print")
    ap.add_argument("--timeout", type=int, default=10, help="seconds per case")
    ap.add_argument(
        "--strings", action="store_true", help="also compare str() and srepr()"
    )
    args = ap.parse_args()

    use_alarm = hasattr(signal, "SIGALRM")
    if use_alarm:
        signal.signal(signal.SIGALRM, _alarm)
    rng = random.Random(args.seed)
    results: Counter[str] = Counter()
    shown = 0
    for _ in range(args.cases):
        funcs = FUNCS + COMPLEX_FUNCS if args.complex else FUNCS
        p = program(
            rng,
            args.depth,
            constants=args.constants,
            floats=args.floats,
            funcs=funcs,
            expand=args.expand,
            assumptions=args.assumptions,
            diff=args.diff,
            undefined=args.undefined,
            subs=args.subs,
            minmax=args.minmax,
            numeric=args.numeric,
        )
        try:
            if use_alarm:
                signal.alarm(args.timeout)
            try:
                theirs = build(p, sympy)
            except _Timeout:
                results["skipped (SymPy timeout)"] += 1
                continue
            except Exception:  # noqa: BLE001 - SymPy itself failed
                results["skipped (SymPy error)"] += 1
                continue
            try:
                built = build(p, s)
                ours = exact(built)
            except _Timeout:
                results["bela timeout"] += 1
                print(f"TIMEOUT {p}")
                continue
            except (Exception, BaseException) as e:
                if isinstance(e, KeyboardInterrupt):
                    raise
                results["bela error"] += 1
                if shown < args.show:
                    print(f"ERROR {p}\n  {e!r}\n")
                    shown += 1
                continue
        finally:
            if use_alarm:
                signal.alarm(0)
        if ours == theirs:
            results["exact"] += 1
            if args.values:
                try:
                    if use_alarm:
                        signal.alarm(args.timeout)
                    for kind, node, a, b in compare_values(built):
                        results[f"values {kind}"] += 1
                        if shown < args.show:
                            print(
                                f"value {kind}: {node}: sympy_bela {a}, sympy {b}\n  program {p}\n"
                            )
                            shown += 1
                except _Timeout:
                    results["values skipped (timeout)"] += 1
                finally:
                    if use_alarm:
                        signal.alarm(0)
            if args.facts:
                try:
                    if use_alarm:
                        signal.alarm(args.timeout)
                    for kind, node, fact, a, b in compare_facts(built):
                        results[f"facts {kind}"] += 1
                        # Wrong facts are shown first; others while room remains.
                        room = args.show if kind == "wrong" else args.show // 2
                        if shown < room:
                            print(
                                f"fact {kind}: {node}.is_{fact}: sympy_bela {a}, sympy {b}\n  program {p}\n"
                            )
                            shown += 1
                except _Timeout:
                    results["facts skipped (timeout)"] += 1
                finally:
                    if use_alarm:
                        signal.alarm(0)
            if args.strings:
                for name, a, b in [
                    ("str", str(built), str(theirs)),
                    # Dummy indexes come from Python's hash of each library's
                    # own objects, so they can't agree.
                    ("srepr", _undummy(s.srepr(built)), _undummy(sympy.srepr(theirs))),
                ]:
                    if a != b:
                        results[f"{name} differs"] += 1
                        if shown < args.show:
                            print(f"{name} {p}\n  sympy_bela {a}\n  sympy {b}\n")
                            shown += 1
            continue
        results["different"] += 1
        if shown < args.show:
            print(
                f"program {p}\n  sympy_bela {raw(ours)[:400]}\n  sympy {raw(theirs)[:400]}\n"
            )
            shown += 1
    print(f"{args.cases} random expressions, depth {args.depth}, seed {args.seed}:")
    for k, v in results.most_common():
        print(f"  {k:26} {v:6}  ({100 * v / args.cases:.2f}%)")


if __name__ == "__main__":
    main()
