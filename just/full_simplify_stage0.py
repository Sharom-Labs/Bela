# /// script
# requires-python = ">=3.11"
# dependencies = []  # SymPy comes from the project's installed environment.
# ///
"""Run the corpus-only egg experiment and independently ball-check its output."""

import argparse
import json
import math
import os
import re
import subprocess
from fractions import Fraction
from pathlib import Path

import simp_audit as audit
import sympy as sp

BINARY = (
    audit.ROOT
    / "target/full-simplify-stage0/debug"
    / ("full-simplify-stage0.exe" if os.name == "nt" else "full-simplify-stage0")
)
OPS = {
    "add": sp.Add,
    "mul": sp.Mul,
    "pow": sp.Pow,
    "abs": sp.Abs,
    "min": sp.Min,
    "max": sp.Max,
    "lt": sp.Lt,
    "le": sp.Le,
    "ite": lambda predicate, yes, no: sp.Piecewise((yes, predicate), (no, True)),
}
HEADS = {v: k for k, v in OPS.items() if k != "ite"}


class Codec:
    def __init__(self):
        self.atoms = {}
        self.reverse = {}

    def encode(self, expr):
        if expr.is_Rational:
            return f"{expr.p}/{expr.q}"
        if expr.func == sp.Piecewise and expr.args[-1][1] == sp.true:
            result = self.encode(expr.args[-1][0])
            for value, condition in reversed(expr.args[:-1]):
                result = f"(ite {self.encode(condition)} {self.encode(value)} {result})"
            return result
        if expr.func in (sp.Gt, sp.Ge):
            op = "lt" if expr.func == sp.Gt else "le"
            return f"({op} {self.encode(expr.args[1])} {self.encode(expr.args[0])})"
        if expr.func in HEADS:
            return f"({HEADS[expr.func]} {' '.join(self.encode(a) for a in expr.args)})"
        if expr not in self.atoms:
            name = f"atom{len(self.atoms)}"
            self.atoms[expr] = name
            self.reverse[name] = expr
        return self.atoms[expr]

    def decode(self, text):
        tokens = iter(re.findall(r"[()]|[^\s()]+", text))

        def read(token):
            if token != "(":
                return (
                    self.reverse[token] if token in self.reverse else sp.Rational(token)
                )
            op = OPS[next(tokens)]
            return op(*(read(a) for a in iter(tokens.__next__, ")")))

        expr = read(next(tokens))
        if next(tokens, None) is not None:
            raise ValueError("trailing output from egg")
        return expr


def radical_lemma(expr):
    """Exact integer-square/cube identities on closed positive surds, no CAS simplify."""
    if expr.func != sp.Pow or expr.exp not in (sp.S.Half, sp.Rational(1, 3)):
        return None
    a, term = expr.base.as_coeff_Add()
    b, rad = term.as_coeff_Mul()
    if not (
        a.is_Integer
        and b.is_Integer
        and rad.func == sp.Pow
        and rad.exp == sp.S.Half
        and rad.base.is_Integer
        and rad.base > 0
    ):
        return None
    a, b, c = int(a), int(b), int(rad.base)
    if expr.exp == sp.S.Half:
        d = a * a - b * b * c
        if a <= 0 or d <= 0 or b == 0 or math.isqrt(d) ** 2 != d:
            return None
        # u>v>=0, 2 sqrt(uv)=|b|sqrt(c); the sign selects the principal root.
        u, v = sp.Rational(a + math.isqrt(d), 2), sp.Rational(a - math.isqrt(d), 2)
        return sp.sqrt(u) + (1 if b > 0 else -1) * sp.sqrt(v)
    # Compare coefficients against (k + sqrt(c))^3, with a bounded search.
    for k in range(1, 33):
        if (a, b) == (k**3 + 3 * k * c, 3 * k * k + c):
            return k + rad
    return None


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("baseline", type=Path, help="JSON from just simp-audit")
    args = parser.parse_args()
    baseline = json.loads(args.baseline.read_text(encoding="utf-8"))
    cases = [c for c in audit.load_cases() if c.category in {"piecewise", "radicals"}]
    reference = baseline["engines"]["bela"]
    for category in {c.category for c in cases}:
        if {r["id"] for r in reference["cases"] if r["category"] == category} != {
            c.id for c in cases if c.category == category
        }:
            parser.error(f"baseline case IDs differ for {category}")
    rows = []
    for case in cases:
        source, target = audit.compile_case(sp, case)
        codec = Codec()
        fields = [codec.encode(source)]
        for expr in sp.preorder_traversal(source):
            lemma = radical_lemma(expr)
            if lemma is not None:
                fields.extend((codec.encode(expr), codec.encode(lemma)))
        rows.append((case, source, target, codec, "\t".join(fields)))
    completed = subprocess.run(
        [BINARY],
        check=True,
        encoding="ascii",
        capture_output=True,
        timeout=15,
        input="\n".join(row[-1] for row in rows) + "\n",
    )
    stats = {}
    with audit.BallOracle(audit.ORACLE) as oracle:
        for (case, source, target, codec, _), line in zip(
            rows, completed.stdout.splitlines(), strict=True
        ):
            result = codec.decode(line)
            statuses = set()
            for values in case.points:
                point = dict(zip(case.variables, map(Fraction, values), strict=True))
                original = audit.encode(oracle, source, point)
                state, detail = audit.judge(oracle, original, result, point)
                statuses.add(state)
                if state != "pass":
                    print(f"{case.id}: {state} at {values}: {detail}")
            score = stats.setdefault(
                case.category,
                {"cases": 0, "size": 0, "exact": 0, "wrong": 0, "unknown": 0},
            )
            score["cases"] += 1
            score["wrong"] += "wrong" in statuses
            score["unknown"] += "wrong" not in statuses and "unverified" in statuses
            if statuses == {"pass"}:
                score["size"] += audit.size(result) <= audit.size(target)
                score["exact"] += result == target
    for category, score in sorted(stats.items()):
        ref = reference["summary"][category]
        print(
            f"{category}: {score}; dialect size={ref['target_size_hits']}, exact={ref['exact_hits']}"
        )
    return int(any(score["wrong"] for score in stats.values()))


if __name__ == "__main__":
    raise SystemExit(main())
