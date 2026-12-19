"""Exact full-factor certificates for two more dimensionally impossible QRs."""

# Repository paths for directly executed tooling scripts.
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[4]))
sys.path.insert(0, str(Path(__file__).resolve().parents[4] / "just"))


import json

import pytest
import sympy as S
import sympy_bela.sympy as R
from sympy.core.traversal import bottom_up
from verified_sympy_bugs import corrected

from just.fuzzing._fuzz_gen import build
from just.fuzzing._fuzz_ops import outcome, text

DATA = json.loads((Path(__file__).parents[1] / "data/qr_defined_span.json").read_text())
CASES = {row["id"]: row for row in DATA["cases"]}


def reduce_norms(expression, t, u, n, p):
    """Exact quotient-ring identity, NOT a numeric equality test."""
    numerator, _ = S.fraction(S.cancel(expression))
    remainder = S.reduced(numerator, [t**2 - n, u**2 - p], t, u)[1]
    return S.cancel(remainder)


def definition(a, b, c, d, e, f, t, u):
    n = a**2 + d**2
    determinant = a * e - b * d
    p = determinant**2 / n
    q = S.Matrix(
        [[a / t, -d * determinant / (n * u)], [d / t, a * determinant / (n * u)]]
    )
    r = S.Matrix(
        [
            [t, (a * b + d * e) / t, (a * c + d * f) / t],
            [0, u, determinant * (-d * c + a * f) / (n * u)],
        ]
    )
    return q, r, n, p


@pytest.mark.parametrize("ident", CASES)
def test_every_native_factor_entry_has_the_independent_definition(ident):
    row = CASES[ident]
    source_matrix = build(row["case"]["desc"], S)
    native_matrix = build(row["case"]["desc"], R)
    actual = native_matrix.QRdecomposition()
    assert [factor.shape for factor in actual] == [(2, 2), (2, 3)]
    assert ("ok", text(actual, R)) == corrected(
        ("qr.full-span", ident), tuple(row["sympy"])
    )
    assert outcome(row["case"], S) == row["sympy"]
    assert [factor.shape for factor in S.sympify(row["sympy"][1])] == [(2, 3), (3, 3)]

    a, b, c, d, e, f = source_matrix
    assert a.is_positive and all(value.is_real for value in (a, b, d, e))
    determinant = S.cancel(a * e - b * d)
    assert determinant != 0
    t, u = S.symbols("t u", positive=True)
    expected_q, expected_r, n, p = definition(a, b, c, d, e, f, t, u)

    def remove_radical(node):
        if not (node.is_Pow and node.exp.is_Rational and node.exp.q == 2):
            return node
        if S.cancel(node.base - n) == 0:
            return t**node.exp.p
        assert S.cancel(node.base - p) == 0, node
        return u**node.exp.p

    for factor, expected in zip(actual, (expected_q, expected_r)):
        parsed = S.sympify(R.srepr(factor))
        replaced = parsed.applyfunc(lambda entry: bottom_up(entry, remove_radical))
        for expression in replaced - expected:
            assert reduce_norms(expression, t, u, n, p) == 0


@pytest.mark.parametrize("ident", CASES)
def test_complete_reference_drift_fails_closed(ident):
    with pytest.raises(AssertionError, match="reference drifted"):
        corrected(("qr.full-span", ident), ("ok", "changed complete factors"))
