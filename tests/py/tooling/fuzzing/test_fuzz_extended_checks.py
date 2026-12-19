"""Counterexamples must be justified without calling the tested producer."""

import sys
from pathlib import Path

import pytest
import sympy_bela.sympy as m

ROOT = Path(__file__).resolve().parents[4]
sys.path[:0] = [str(ROOT), str(ROOT / "just")]

from just.fuzzing._fuzz_result_check import check, verdicts

x, n = m.symbols("x n")
fx = m.Function("f")(x)
A = m.Matrix([[2, 1], [1, 2]])


@pytest.mark.parametrize(
    ("op", "args", "result", "obligation"),
    [
        ("limit", [m.sin(x) / x, x, 0], m.Integer(2), "limit-quotient-jet"),
        ("series", [m.sin(x), x, 0, 4], x, "series-coefficient"),
        ("summation", [x, (x, 1, n)], n * n, "finite-summation"),
        ("product", [x, (x, 1, 4)], m.Integer(25), "finite-product"),
        ("solveset", [x * x - 1, x], m.FiniteSet(1), "real-set-membership"),
        ("solve_univariate_inequality", [x > 1, x], x >= 1, "real-set-membership"),
        (
            "reduce_inequalities",
            [[x > 1, x < 3], [x]],
            m.And(x > 1, x < 4),
            "real-set-membership",
        ),
        ("MatrixBase.inv", [A], m.eye(2), "inverse-residual"),
        ("MatrixBase.rank", [A], 1, "matrix-rank"),
        ("MatrixBase.eigenvals", [A], {m.Integer(1): 2}, "characteristic-polynomial"),
        (
            "MatrixBase.eigenvects",
            [A],
            [(m.Integer(1), 1, [m.Matrix([1, 1])])],
            "eigenvector-residual",
        ),
        ("factor", [x * x - 1], x - 1, "factor-reconstruction"),
        ("simplify", [x * x - 1], x - 1, "simplification-equivalence"),
        ("integrate", [x, x], x**2, "antiderivative"),
        ("solve", [x - 1, x], [m.Integer(1), m.Integer(2)], "solution-residual"),
        ("dsolve", [fx.diff(x) - fx, fx], m.Eq(fx, x), "ode-residual"),
    ],
)
def test_wrong_answers_are_refuted(op, args, result, obligation):
    row = check(m, [("python", op, args, {}, result)])
    assert row["kind"] == "refuted", row
    assert row["obligation"] == obligation
    assert row["counterexample"]


def test_periodic_representative_is_not_mistaken_for_global_solution():
    row = check(
        m,
        [
            (
                "python",
                "solve_univariate_inequality",
                [m.sin(x) > 0, x],
                {},
                m.Interval.open(0, m.pi),
            )
        ],
    )
    assert row["kind"] == "unknown", row


def test_unknowns_distinguish_deferred_producer_from_checker_gap():
    row = check(
        m, [("python", "integrate", [m.sin(x), x], {}, m.Integral(m.sin(x), x))]
    )
    assert row["unknown_stages"] == {"producer-deferred": 1}
    expr = m.Function("f")(x)
    old = verdicts(m, "simplify", [expr], {}, expr, recover=False)[0]
    row = check(m, [("python", "simplify", [expr], {}, expr)])
    assert old["kind"] == "unknown"
    assert row["kind"] == "proven-by-exact-check"
    assert row["recovered"] == {old["reason"]: 1}
