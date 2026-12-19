"""QR's orthonormal columns cannot exceed their coordinate support dimension."""

import pytest
import sympy
import sympy_bela.sympy as sympy_bela
from verified_sympy_bugs import corrected


def row_supported_matrix(lib, case):
    x, z = lib.symbols("x z")
    r = lib.Symbol("r", real=True)
    if case == "original":
        # Original backlog record 1794882594:241.
        a, b = r + x, x / z
    elif case == "minimal":
        # Project shrinker: 59 attempts, description cost 11 -> 7.
        a, b = x + 1, lib.Integer(2)
    else:
        raise AssertionError(case)
    return lib.Matrix([[0, 0], [a, b]]), a, b


@pytest.mark.parametrize("case", ["original", "minimal"])
def test_complete_native_qr_has_the_definition_certified_factors(case):
    matrix, a, b = row_supported_matrix(sympy, case)
    ref_q, ref_r = matrix.QRdecomposition()
    # Whatever the entries in their second row, these two columns cannot be
    # orthonormal: both lie in span((0, 1)), so their Gram matrix is singular.
    assert list(ref_q[0, :]) == [0, 0]
    expected_shapes = corrected(
        ("qr.single-row-support", case), ("ok", ref_q.shape, ref_r.shape)
    )
    native, _, _ = row_supported_matrix(sympy_bela, case)
    q, r = native.QRdecomposition()
    assert ("ok", q.shape, r.shape) == expected_shapes
    # Derived independently, for a != 0: normalize the first column, then
    # project the second onto it. |a|/a = conjugate(a)/|a|. This proves the
    # full factors, not just a rank/shape adjustment or sampled equality.
    expected_q = sympy.Matrix([[0], [a / sympy.Abs(a)]])
    expected_r = sympy.Matrix([[sympy.Abs(a), sympy.Abs(a) * b / a]])
    actual_q = sympy.sympify(sympy_bela.srepr(q))
    actual_r = sympy.sympify(sympy_bela.srepr(r))
    for actual, expected in ((actual_q, expected_q), (actual_r, expected_r)):
        assert actual.shape == expected.shape
        assert all(sympy.cancel(value) == 0 for value in actual - expected)


@pytest.mark.parametrize("case", ["original", "minimal"])
@pytest.mark.parametrize("point", [0, 1, 2])
def test_native_factors_reconstruct_and_are_orthonormal(case, point):
    a, _, _ = row_supported_matrix(sympy_bela, case)
    q, r = a.QRdecomposition()
    x, z = sympy_bela.symbols("x z")
    real_r = sympy_bela.Symbol("r", real=True)
    substitutions = {
        real_r: point + 2,
        x: sympy_bela.Rational(point + 1, 2) + sympy_bela.I * sympy_bela.Rational(point + 1, 3),
        z: point + 3 - sympy_bela.I,
    }
    an, qn, rn = [m.subs(substitutions).evalf(60) for m in (a, q, r)]
    assert max(abs(complex(v)) for v in qn * rn - an) < 1e-45
    assert max(abs(complex(v)) for v in qn.H * qn - sympy_bela.eye(1)) < 1e-45


@pytest.mark.parametrize("lib", [sympy, sympy_bela])
def test_independent_coordinate_support_does_not_cap_rank(lib):
    x = lib.Symbol("x")
    a = lib.Matrix([[1, x], [0, 1]])
    q, r = a.QRdecomposition()
    assert q.shape == r.shape == (2, 2)
    assert q.H * q == lib.eye(2)
    assert q * r == a


@pytest.mark.parametrize("lib", [sympy, sympy_bela])
def test_zero_first_column_uses_the_second_column(lib):
    a = lib.Matrix([[0, 0], [0, 2]])
    q, r = a.QRdecomposition()
    assert q == lib.Matrix([[0], [1]])
    assert r == lib.Matrix([[0, 2]])
    assert q * r == a


@pytest.mark.parametrize("lib", [sympy, sympy_bela])
def test_zero_matrix_has_empty_reduced_factors(lib):
    q, r = lib.zeros(2).QRdecomposition()
    assert q.shape == (2, 0)
    assert r.shape == (0, 2)


def test_reviewed_shape_correction_fails_closed():
    with pytest.raises(AssertionError, match="reference drifted"):
        corrected(("qr.single-row-support", "original"), ("ok", (2, 1), (1, 2)))
    untouched = ("ok", (2, 2), (2, 2))
    assert corrected(("qr.single-row-support", "unreviewed"), untouched) == untouched
