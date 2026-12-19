"""A closed endpoint of an Xnor interval must not become strict."""

from fractions import Fraction

import pytest
import sympy
import sympy_bela.sympy as sympy_bela
from verified_sympy_bugs import corrected


def expression(lib, case):
    x, y = lib.symbols("x y")
    if case == "minimal":
        return lib.Xor(0 >= -y, lib.true, y > -1)
    return lib.Xor(
        x,
        lib.Xor(
            lib.Float("1e-20", 60) >= -y,
            lib.true,
            y + 4 + lib.Float("3.14159", 30) > lib.Float("1.0", 30) ** -2,
        ),
    )


@pytest.mark.parametrize("case", ["minimal", "original"])
def test_complete_reviewed_xor_endpoint_outcome(case):
    reference = ("ok", sympy.srepr(sympy.simplify(expression(sympy, case))))
    expected = corrected(("simplify.xor-closed-endpoint", case), reference)
    assert ("ok", sympy_bela.srepr(sympy_bela.simplify(expression(sympy_bela, case)))) == expected


@pytest.mark.parametrize("point", [-2, -1, Fraction(-1, 2), 0, 1])
def test_minimized_xnor_truth_table_from_definitions(point):
    # XOR(A, True, B) = (A == B). At y=-1 both predicates are false,
    # so the result is TRUE, not the false returned by simplified SymPy.
    expected = (point >= 0) == (point > -1)
    y = sympy_bela.Symbol("y")
    value = sympy_bela.Rational(point.numerator, point.denominator)
    original = expression(sympy_bela, "minimal")
    assert bool(original.subs(y, value)) == expected
    assert bool(sympy_bela.simplify(original).subs(y, value)) == expected


@pytest.mark.parametrize("choice", [False, True])
def test_original_floats_preserve_truth_at_and_around_boundary(choice):
    py, ny = sympy.Symbol("y"), sympy_bela.Symbol("y")
    px, nx = sympy.Symbol("x"), sympy_bela.Symbol("x")
    pe = expression(sympy, "original")
    ne = expression(sympy_bela, "original")
    ps, ns = sympy.simplify(pe), sympy_bela.simplify(ne)
    pb = sympy.Float("1.0", 30) - (4 + sympy.Float("3.14159", 30))
    nb = sympy_bela.Float("1.0", 30) - (4 + sympy_bela.Float("3.14159", 30))
    for step in (-1, 0, 1):
        po = pe.subs({px: choice, py: pb + step * sympy.Rational(1, 10**25)})
        no = ne.subs({nx: choice, ny: nb + step * sympy_bela.Rational(1, 10**25)})
        actual = ns.subs({nx: choice, ny: nb + step * sympy_bela.Rational(1, 10**25)})
        assert str(no) == str(actual) == str(po)
    assert pe.subs({px: choice, py: pb}) != ps.subs({px: choice, py: pb})
