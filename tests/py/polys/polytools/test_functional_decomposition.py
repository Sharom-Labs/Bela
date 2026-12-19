"""Integer decomposition finds nonmonic components (T0510)."""

from sympy_bela.sympy import Poly, Symbol, decompose, expand


def test_decompose_nonmonic_inner_over_integers():
    x = Symbol("x")
    f = 4 * x**4 + 4 * x**3 + x**2 + 1
    outer, inner = decompose(f)
    assert all(Poly(part, x).domain.is_ZZ for part in (outer, inner))
    assert expand(outer.subs(x, inner)) == f
