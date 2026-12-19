"""Build provenance-tagged variations of SymPy assumptions regressions.

Use --write to regenerate the shared JSON. The compact expression encoding is
int, symbol, or [operator, operands...]; it is data, not eval'd Python.
"""

import argparse
import json
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
CORPUS = ROOT / "crates/bela-assumptions-checked/testdata/native_order.json"
REL = "https://github.com/sympy/sympy/blob/sympy-1.14.0/sympy/assumptions/tests/test_rel_queries.py"
TUTORIAL = "https://docs.sympy.org/1.14.0/tutorials/intro-tutorial/simplification.html"
GUIDE = "https://docs.sympy.org/1.14.0/guides/assumptions.html"
ISSUE = "SymPy issue "


def op(name):
    return lambda *args: [name, *args]


add, mul, pow_ = map(op, ("add", "mul", "pow"))
log, exp, sqrt, abs_, min_, max_ = map(op, ("log", "exp", "sqrt", "abs", "min", "max"))
lt, le, eq, ne = map(op, ("lt", "le", "eq", "ne"))
rat = op("rat")
x, y, z, w = ["x", "y", "z", "w"]


def cases():
    def emit(name, source, seed, query, premises, answer=True):
        return {
            "id": f"{name}-{seed:02}",
            "source": source,
            "query": query,
            "premises": premises,
            "answer": answer,
        }

    # Each family transforms a cited upstream question by changing thresholds,
    # rational slopes and/or branch; index 0 retains the original compact
    # domain (0 < x < 1), or the base symbolic relation, where applicable.
    for seed in range(16):
        h = seed + 1
        p = 2 + seed % 4
        q = 1 + seed % 3
        shift = rat(seed, 3)
        left = add(x, shift)
        right = add(y, h)
        floor = le(1, left)
        gap = lt(left, right)
        ceiling = le(right, 4 * h + 3)
        positive = [floor, gap, ceiling]
        neg = [le(left, -1), gap, le(right, -1)]
        band = [lt(0, x), lt(x, h)]
        below = add(x, -h)
        above = add(h, mul(-1, x))
        yield emit("compact-abs", ISSUE + "23164", seed, eq(abs_(below), above), band)
        yield emit(
            "compact-sqrt-square",
            ISSUE + "23164",
            seed,
            eq(sqrt(pow_(below, 2)), above),
            band,
        )
        yield emit("compact-abs-bound", ISSUE + "23164", seed, lt(abs_(below), h), band)
        yield emit(
            "compact-abs-wrong-branch",
            ISSUE + "23164",
            seed,
            le(abs_(below), below),
            band,
            False,
        )
        yield emit("strict-sign", ISSUE + "25195", seed, lt(0, left), [lt(h, left)])
        yield emit(
            "scaled-assuming",
            ISSUE + "25200",
            seed,
            le(x, y),
            [le(mul(h + 1, x), mul(h + 1, y))],
        )
        yield emit(
            "affine-chain",
            REL + "#:~:text=test_number_line_properties",
            seed,
            lt(x, w),
            [le(mul(h, x), y), le(y, mul(q, z)), lt(mul(q, z), mul(h, w))],
        )
        yield emit(
            "affine-combine",
            REL + "#:~:text=test_rel_queries",
            seed,
            le(add(x, y), -1),
            [le(add(mul(2, x), y), -3 * h), le(add(x, mul(2, y)), -3 * h)],
        )
        yield emit(
            "affine-equality",
            REL + "#:~:text=test_equality",
            seed,
            eq(x, rat(h, p)),
            [eq(add(mul(p, x), y), 2 * h), eq(y, h)],
        )
        yield emit(
            "affine-diseq",
            REL + "#:~:text=test_equality",
            seed,
            ne(x, rat(h + 1, p)),
            [eq(add(mul(p, x), y), 2 * h), eq(y, h)],
        )
        yield emit(
            "product-positive-factor",
            REL + "#:~:text=test_failing_number_line_properties",
            seed,
            lt(mul(left, z), mul(right, z)),
            [gap, lt(h, z)],
        )
        yield emit(
            "product-negative-factor",
            REL + "#:~:text=test_failing_number_line_properties",
            seed,
            le(mul(left, z), mul(right, z)),
            [gap, lt(z, -h)],
            False,
        )
        yield emit(
            "reciprocal",
            REL + "#:~:text=Multiplicative%20inverse",
            seed,
            lt(pow_(right, -1), pow_(left, -1)),
            positive,
        )
        yield emit(
            "negative-reciprocal",
            REL + "#:~:text=Multiplicative%20inverse",
            seed,
            lt(pow_(right, -1), pow_(left, -1)),
            neg,
        )
        yield emit(
            "sqrt-order",
            GUIDE + "#:~:text=sqrt(x**2)",
            seed,
            lt(sqrt(left), sqrt(right)),
            positive,
        )
        yield emit(
            "sqrt-square-bound",
            GUIDE + "#:~:text=sqrt(x**2)",
            seed,
            le(h, sqrt(left)),
            [le(h * h, left)],
        )
        yield emit(
            "log-order",
            TUTORIAL + "#logarithms",
            seed,
            le(log(right), log(left)),
            positive,
            False,
        )
        yield emit(
            "log-positive",
            TUTORIAL + "#logarithms",
            seed,
            lt(0, log(left)),
            [lt(h, left)],
        )
        yield emit(
            "log-negative",
            TUTORIAL + "#logarithms",
            seed,
            lt(log(left), 0),
            [lt(0, left), lt(left, rat(1, h))],
        )
        yield emit(
            "exp-via-sum",
            REL + "#:~:text=test_rel_queries",
            seed,
            lt(exp(left), exp(right)),
            positive,
        )
        yield emit(
            "even-power",
            TUTORIAL + "#powers",
            seed,
            lt(pow_(right, 2 * p), pow_(left, 2 * p)),
            neg,
        )
        yield emit(
            "odd-power",
            TUTORIAL + "#powers",
            seed,
            lt(pow_(left, 2 * q + 1), pow_(right, 2 * q + 1)),
            [gap],
        )
        yield emit(
            "maximum-upper",
            "https://docs.sympy.org/1.14.0/modules/functions/elementary.html#sympy.functions.elementary.miscellaneous.Max",
            seed,
            lt(max_(left, right, z), h),
            [lt(left, h), lt(right, h), lt(z, h)],
        )
        yield emit(
            "minimum-lower",
            "https://docs.sympy.org/1.14.0/modules/functions/elementary.html#sympy.functions.elementary.miscellaneous.Min",
            seed,
            le(min_(left, right, z), h),
            [lt(h, left), lt(h, right), lt(h, z)],
            False,
        )
        # Product/squares are bounded term-wise by exact projected intervals.
        # The closed box implies x² + xy - y² >= 9h² - 4h² - h².
        # The y upper endpoint needs projection through an auxiliary z.
        poly = add(pow_(x, 2), mul(x, y), mul(-1, pow_(y, 2)))
        yield emit(
            "polynomial-interval",
            REL + "#:~:text=Multiplication%20and%20division",
            seed,
            lt(0, poly),
            [le(mul(2, y), z), le(z, 2 * h), le(-h, y), le(3 * h, x), le(x, 4 * h)],
        )


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--write", action="store_true")
    args = parser.parse_args()
    data = (
        "[\n"
        + ",\n".join("  " + json.dumps(row, separators=(",", ":")) for row in cases())
        + "\n]\n"
    )
    if args.write:
        CORPUS.write_text(data)
    else:
        assert CORPUS.read_text() == data, "stale native_order.json; run with --write"
