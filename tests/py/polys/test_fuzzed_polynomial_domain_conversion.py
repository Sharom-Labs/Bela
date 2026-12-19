"""Composite-domain conversion failures and module membership diagnostics."""

import pytest
from sympy_bela.sympy import QQ, ZZ, Matrix, Symbol, nan, oo, sin, sqrt
from sympy_bela.sympy.matrices.normalforms import smith_normal_decomp
from sympy_bela.sympy.polys.polyerrors import CoercionFailed, PolynomialError


def test_composite_domain_expression_errors_report_the_whole_expression():
    x, y, z = map(Symbol, "xyz")
    k = QQ.poly_ring(x, y)
    expr = z * (x + 2) + 1
    with pytest.raises(
        ValueError, match=r"expected an expression convertible to a polynomial in Polynomial ring"
    ) as error:
        k.from_sympy(expr)
    assert str(error.value).endswith(f"got {expr}")
    with pytest.raises(ValueError, match="got z"):
        k.new(z)
    with pytest.raises(CoercionFailed):
        k.convert(z)
    assert k.from_sympy(x + y) == k.new(x + y)


def test_rational_function_conversion_diagnostics():
    x, y, z = map(Symbol, "xyz")
    with pytest.raises(ValueError, match=r"Rational function field in x over ZZ.*got nan"):
        ZZ.frac_field(x).from_sympy(nan)
    with pytest.raises(ValueError, match=r"Rational function field in x, y over QQ.*got z"):
        QQ.frac_field(x, y).new(z)


def test_smith_conversion_preserves_the_composite_domain_diagnostic():
    x = Symbol("x")
    with pytest.raises(
        ValueError, match=r"expected an expression convertible to a polynomial.*got sqrt\(2\)"
    ):
        smith_normal_decomp(Matrix((1, sqrt(2))), domain=QQ.poly_ring(x))


def test_old_polynomial_module_constructor_and_membership_diagnostics():
    x = Symbol("x")
    module = QQ.old_poly_ring(x, order="ilex").free_module(2)
    with pytest.raises(PolynomialError, match=r"sin\(x\) contains an element of the set of generators"):
        module.submodule([sin(x), 0])
    sub = module.submodule([x, 0], [0, x])
    with pytest.raises(ValueError, match=r"\(\[oo, 0\],\) not a subset of <"):
        sub.submodule([oo, 0])
