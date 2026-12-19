"""Composite extraction keeps the public positive fresh Dummy contract."""

from sympy_bela.sympy import Poly, sin, symbols
from sympy_bela.sympy.solvers.bivariate import bivariate_type


def test_composite_uses_a_fresh_positive_symbol():
    x, y = symbols("x y")

    def call():
        return bivariate_type((x + y) ** 2 - 3, x, y)

    g, p, u = call()
    assert g == x + y
    assert p == u**2 - 3
    assert u.is_positive is True
    assert u != call()[2]


def test_non_recursive_mode_accepts_poly_and_expression_first_test():
    x, y = symbols("x y")
    for f in [Poly((x + y) ** 2 - 3, x, y), sin(x * y)]:
        g, p, u = bivariate_type(f, x, y, first=False)
        assert (
            p.subs(u, g).expand()
            == (f.as_expr() if isinstance(f, Poly) else f).expand()
        )
