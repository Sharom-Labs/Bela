"""A certified full QR basis needs no expanded zero residual."""

# Repository paths for directly executed tooling scripts.
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[4]))
sys.path.insert(0, str(Path(__file__).resolve().parents[4] / "just"))


import pytest
import sympy as S
import sympy_bela.sympy as R
from sympy.core.traversal import bottom_up
from verified_sympy_bugs import corrected

from just.fuzzing._fuzz_ops import text


def matrix(lib, case):
    x, z = lib.symbols("x z")
    if case == "original":
        # Raw1794731121:197. The actual shrinker made20 attempts without
        # preserving the timeout in a cheaper descriptor. Do not mislabel
        # the separate small algebraic control as that actual shrink.
        w, a, b = x / z, lib.Rational(3, 4), lib.Integer(5)
        c, d = lib.Symbol("q", rational=True), lib.exp(100)
    else:
        w, a, b, c, d = (
            x,
            lib.Integer(1),
            lib.Integer(1),
            lib.Integer(2),
            lib.Integer(3),
        )
    return lib.Matrix([[w, a, c], [b, 0, d]]), (w, a, b, c, d)


def definition_factors(values):
    w, a, b, c, d = values
    n = S.Abs(w) ** 2 + b**2
    t = S.sqrt(n)
    q = S.Matrix([[w, b], [b, -S.conjugate(w)]]) / t
    r = S.Matrix(
        [
            [t, a * S.conjugate(w) / t, (S.conjugate(w) * c + b * d) / t],
            [0, a * b / t, (b * c - w * d) / t],
        ]
    )
    return q, r


def exact_norm_identity(expression):
    # |u|^(2n)=(u*conjugate(u))^n, including inverse norms on the
    # defined domain. x is arbitrary complex; z!=0 is required by x/z.
    # Introduce squared moduli, NOT positive/real assumptions on x or z.
    x, z = S.symbols("x z")
    xx = S.Symbol("xx", nonnegative=True)
    zz = S.Symbol("zz", positive=True)
    for _ in range(3):
        expression = expression.replace(
            lambda e: (
                e.is_Pow
                and e.base.func == S.Abs
                and e.exp.is_Integer
                and e.exp % 2 == 0
            ),
            lambda e: (e.base.args[0] * S.conjugate(e.base.args[0])) ** (e.exp / 2),
        )
        expression = bottom_up(
            expression, lambda e: S.Pow(S.cancel(e.base), e.exp) if e.is_Pow else e
        )
        expression = (
            S.cancel(expression)
            .subs(x * S.conjugate(x), xx)
            .subs(z * S.conjugate(z), zz)
        )
        expression = S.simplify(expression)
    return expression


@pytest.mark.parametrize("case", ["original", "small-control"])
def test_complete_factors_have_the_independent_definition(case):
    expected_matrix, values = matrix(S, case)
    expected = expected_matrix.QRdecomposition()
    native, _ = matrix(R, case)
    actual = native.QRdecomposition()
    # This is NOT a harmless representation difference: the reference
    # returns three purported orthonormal columns in two dimensions.
    assert expected[0].shape == (2, 3)
    assert expected[1].shape == (3, 3)
    reviewed = corrected(("qr.full-span", case), ("ok", text(expected, S)))
    assert ("ok", text(actual, R)) == reviewed
    defined = definition_factors(values)
    for factor, defined_factor in zip(actual, defined):
        parsed = S.sympify(R.srepr(factor))
        assert parsed.shape == defined_factor.shape
        for value in parsed - defined_factor:
            assert exact_norm_identity(value) == 0
    # The original first two columns have constant nonzero determinant:
    # no probabilistic identity/zero test or assumed generic rank is needed.
    assert expected_matrix[:, :2].det() == -values[1] * values[2]


def test_reviewed_full_outcomes_fail_closed():
    for case in ("original", "small-control"):
        with pytest.raises(AssertionError, match="reference drifted"):
            corrected(("qr.full-span", case), ("ok", "different full factors"))
    unlisted = ("ok", "unlisted full factors")
    assert corrected(("qr.full-span", "unlisted"), unlisted) == unlisted


@pytest.mark.parametrize("case", ["zero", "dependent-first", "tall"])
def test_incomplete_bases_retain_the_original_algorithm(case):
    def observe(lib):
        x = lib.Symbol("x")
        m = {
            "zero": lib.zeros(2, 3),
            "dependent-first": lib.Matrix([[1, 2, x], [0, 0, 1]]),
            "tall": lib.Matrix([[1, 0], [0, 1], [1, 1]]),
        }[case]
        return tuple(lib.srepr(v) for v in m.QRdecomposition())

    assert observe(R) == observe(S)


def test_wide_dyadic_qr_reconstructs_without_inventing_a_fourth_column():
    # An exact full-rank prefix makes all following QR residuals zero.
    data = [[0, R.Float(3) / 8, 4, -2], [-4, 0, -3, -1], [3, -4, -3, 0]]
    a = R.Matrix(data)
    q, r = a.QRdecomposition()
    assert q.shape == (3, 3)
    assert r.shape == (3, 4)
    assert all(abs(v) < 1e-12 for v in q * r - a)
    assert all(abs(v) < 1e-12 for v in q.H * q - R.eye(3))
    old = S.Matrix([[0, S.Float(3) / 8, 4, -2], [-4, 0, -3, -1], [3, -4, -3, 0]])
    assert S.__version__ == "1.14.0"
    assert old.QRdecomposition()[0].shape == (3, 4)
    # Independent permutation expansion of the first three columns.
    assert S.Rational(3, 8) * (3 * -3 - (-4) * -3) + 4 * (-4) * -4 == S.Rational(449, 8)
