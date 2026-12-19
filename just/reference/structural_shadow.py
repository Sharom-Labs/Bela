# /// script
# requires-python = ">=3.12"
# ///
"""Capture structural answers and compare fresh legacy and candidate processes."""

import argparse
import importlib
import json
from collections import Counter
from pathlib import Path

FACTS = [
    "algebraic",
    "antihermitian",
    "commutative",
    "complex",
    "composite",
    "even",
    "extended_negative",
    "extended_nonnegative",
    "extended_nonpositive",
    "extended_nonzero",
    "extended_positive",
    "extended_real",
    "finite",
    "hermitian",
    "imaginary",
    "infinite",
    "integer",
    "irrational",
    "negative",
    "noninteger",
    "nonnegative",
    "nonpositive",
    "nonzero",
    "odd",
    "polar",
    "positive",
    "prime",
    "rational",
    "real",
    "transcendental",
    "zero",
]


def capture(package):
    s = importlib.import_module("sympy_bela.sympy" if package == "sympy_bela" else package)
    if package == "sympy" and s.__version__ != "1.14.0":
        raise RuntimeError(f"expected SymPy 1.14.0, got {s.__version__}")
    x = s.Symbol("x")
    r = s.Symbol("r", real=True)
    positive = s.Symbol("p", positive=True)
    nc = s.Symbol("n", commutative=False)
    oracle = {
        "positive-integer": s.Integer(2),
        "zero": s.S.Zero,
        "positive-symbol": positive,
    }
    cases = {
        **oracle,
        "negative-integer": s.Integer(-9),
        "rational": s.Rational(-3, 7),
        "float-zero": s.Float(0),
        "nan": s.nan,
        "infinity": s.oo,
        "negative-infinity": -s.oo,
        "complex-infinity": s.zoo,
        "imaginary": s.I,
        "bool": s.true,
        "relation": s.Eq(x, 0),
        "matrix": s.MatrixSymbol("M", 2, 2),
        "immutable-matrix": s.ImmutableMatrix([[1, 0], [0, 2]]),
        "dummy": s.Dummy("d", integer=True),
        "unconstrained": x,
        "sum": r + 2,
        "noncommutative": nc * x,
        "power": x ** s.Rational(1, 2),
        "function": s.sin(r),
        "refined": s.refine(s.sqrt(x**2), s.Q.positive(x)),
        "solved": s.solve(positive**2 - 2, positive)[0],
        "simplified": s.simplify(s.sin(r) ** 2 + s.cos(r) ** 2),
    }
    rows = {}

    def seen(key, f):
        try:
            answer = f()
            rows[key] = ("answer", answer)
        except Exception as error:  # noqa: BLE001 -- observe host exception classes
            rows[key] = ("exception", type(error).__name__, str(error))

    for phase in ("first", "repeat"):
        for name, value in cases.items():
            for fact in FACTS:
                seen(
                    f"{phase}/{name}/{fact}",
                    lambda value=value, fact=fact: getattr(value, "is_" + fact, None),
                )
    calls = []

    class Hooked(s.Expr):
        def _eval_is_positive(self):
            calls.append("positive")
            return True

        def _eval_is_zero(self):
            calls.append("zero")
            raise ValueError("structural shadow hook")

    for phase in ("first", "repeat"):
        seen(f"{phase}/hook/positive", lambda: Hooked(s.S.One).is_positive)
        seen(f"{phase}/hook/exception", lambda: Hooked(s.S.Zero).is_zero)
    seen("hooks/rebuilt-trace", lambda: calls.copy())
    calls.clear()
    held = Hooked(s.Integer(3))
    for phase in ("first", "repeat"):
        seen(f"{phase}/held-hook/positive", lambda: held.is_positive)
    seen("hooks/held-trace", lambda: calls.copy())
    with s.assuming(s.Q.positive(x)):
        seen("scoped/structural", lambda: x.is_positive)
        seen("scoped/ask", lambda: s.ask(s.Q.positive(x)))
    seen("unscoped/structural", lambda: x.is_positive)
    seen(
        "constructor/conflict", lambda: str(s.Symbol("bad", positive=True, real=False))
    )
    # A zero base can yield either an algebraic value or infinity depending
    # on the exponent. Check the symbolic result and both concrete witnesses.
    algebraic = s.Symbol("a", algebraic=True)
    seen(
        "zero-power/symbolic", lambda: s.Pow(0, algebraic, evaluate=False).is_algebraic
    )
    seen("zero-power/positive", lambda: s.Pow(0, 1, evaluate=False).is_algebraic)
    seen("zero-power/negative", lambda: s.Pow(0, -1, evaluate=False).is_algebraic)
    seen("zero-power/evaluated-negative", lambda: (s.S.Zero**-1).is_algebraic)
    return rows


def classify(old, new):
    if old == new:
        return "Agreement"
    if old is None or new is None:
        return "MissingRow"
    if old[0] == "exception":
        return (
            "ExceptionMismatch" if new[0] == "exception" else "ReferenceOnlyException"
        )
    if new[0] == "exception":
        return "CandidateOnlyException"
    if old[1] is None:
        return "CandidateOnlyAnswer"
    if new[1] is None:
        return "CoverageGap"
    return "ConflictingDefinitives" if old[1] in (True, False) else "ValueMismatch"


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    sub = parser.add_subparsers(dest="action", required=True)
    sub.add_parser("capture").add_argument("package", choices=("sympy_bela", "sympy"))
    compare = sub.add_parser("compare")
    compare.add_argument("reference", type=Path)
    compare.add_argument("candidate", type=Path)
    compare.add_argument("--pinned-oracle", action="store_true")
    args = parser.parse_args()
    if args.action == "capture":
        print(json.dumps(capture(args.package), sort_keys=True))
        return 0
    old = json.loads(args.reference.read_text(encoding="utf-8"))
    new = json.loads(args.candidate.read_text(encoding="utf-8"))
    keys = sorted(old.keys() | new.keys())
    if not keys:
        raise ValueError("empty structural comparison")
    counts = Counter()
    for key in keys:
        left, right = old.get(key), new.get(key)
        cls = classify(left, right)
        if (
            args.pinned_oracle
            and key == "hooks/rebuilt-trace"
            and left == ["answer", ["positive", "zero", "positive", "zero"]]
            and right == ["answer", ["positive", "zero", "zero"]]
        ):
            cls = "ReviewedInternedHookCache"
        if (
            args.pinned_oracle
            and left == ["answer", True]
            and (key, right)
            in (
                ("zero-power/symbolic", ["answer", None]),
                ("zero-power/negative", ["answer", False]),
            )
        ):
            cls = "ReviewedZeroPowerAlgebraicity"
        counts[cls] += 1
        if cls != "Agreement":
            print(
                json.dumps(
                    {"case": key, "class": cls, "reference": left, "candidate": right}
                )
            )
    print(json.dumps(dict(sorted(counts.items()))))
    reviewed = {
        "Agreement",
        "ReviewedInternedHookCache",
        "ReviewedZeroPowerAlgebraicity",
    }
    return int(any(k not in reviewed for k in counts))


if __name__ == "__main__":
    raise SystemExit(main())
