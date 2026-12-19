"""Master #30180: keep changes of unknown and polynomial degree bounds."""

import pytest
import sympy_bela.sympy as S
from sympy_bela.sympy.integrals.rde import cancel_primitive, rischDE
from sympy_bela.sympy.integrals.risch import DifferentialExtension, derivation


@pytest.mark.parametrize("residue,power", [(1, 0), (2, 0), (3, 2)])
def test_risch_weak_normalizer_substitution(residue, power):
    x = S.Symbol("x")
    de = DifferentialExtension(extension={"D": [S.Poly(1, x)]})
    ya, yd = rischDE(
        S.Poly(residue, x), S.Poly(x, x), S.Poly(x**power, x), S.Poly(1, x), de
    )
    # Master chooses q = x for this simple pole; preserve its unreduced pair.
    assert (ya, yd) == (
        S.Poly(x ** (power + 2) / (power + residue + 1), x),
        S.Poly(x, x),
    )
    y = ya.as_expr() / yd.as_expr()
    assert S.cancel(S.diff(y, x) + residue * y / x - x**power) == 0


@pytest.mark.parametrize("field", [False, True])
def test_primitive_radical_index_does_not_replace_degree_bound(field):
    x, t = S.symbols("x t")
    de = DifferentialExtension(extension={"D": [S.Poly(1, x), S.Poly(1 / x, t)]})
    b = S.Poly(1 / (2 * x), t, field=field)
    q = S.Poly(t**3, t)
    rhs = derivation(q, de) + b * q
    if field:
        rhs = rhs.to_field()
    result = cancel_primitive(b, rhs, 3, de)
    assert result == q
    assert S.cancel((derivation(result, de) + b * result - rhs).as_expr()) == 0
