"""SageMath with Bela in place of SymPy (`BELA_AUTO=1`).

Run with `just test-sage`; elsewhere these tests are skipped.
"""

import os

import pytest

pytest.importorskip("sage.all", reason="needs SageMath")

if os.environ.get("BELA_AUTO") != "1":
    pytest.skip("needs BELA_AUTO=1", allow_module_level=True)

import sympy
from sage.all import (
    AA,
    CC,
    QQ,
    RBF,
    RIF,
    RR,
    SR,
    ZZ,
    ConditionSet,
    Integer,
    QQbar,
    RealField,
    complex_root_of,
    function,
)

x = SR.var("x")
s = sympy.Symbol("x")


def test_sympy_is_bela():
    assert sympy.__name__ == "sympy_bela.sympy"


@pytest.mark.parametrize(
    "polynomial", [x**5 - x - 3, 7 * x**6 - 2 * x**3 + x + 5, x**4 - 11 * x**2 + 3]
)
def test_every_root_becomes_an_algebraic_number(polynomial):
    degree = polynomial.degree(x)
    roots = [complex_root_of(polynomial, i) for i in range(degree)]
    exact = [QQbar(root) for root in roots]
    assert len(set(exact)) == degree
    for root, value in zip(roots, exact, strict=True):
        assert root.is_algebraic()
        assert polynomial.polynomial(QQ)(value) == 0
        assert abs(CC(root.n()) - CC(value)) < 1e-12


def test_minimal_polynomial_of_a_root():
    root = complex_root_of(x**5 - x - 3, 0)
    expected = QQ["x"]([-3, -1, 0, 0, 0, 1])
    assert root.minpoly() == expected
    assert AA(root).minpoly() == expected
    assert repr(root) == "complex_root_of(x^5 - x - 3, 0)"


def test_rational_domain_elements():
    value = sympy.QQ(Integer(3), Integer(7))
    exact = Integer(3) / Integer(7)
    assert QQ(value) == exact
    for field in (RR, CC, RealField(200), RIF):
        assert repr(field(value)) == repr(field(exact))
    assert exact in RIF(value)
    assert RBF(value).contains_exact(exact)


def test_set_with_a_condition():
    converted = ConditionSet(ZZ, x**2 > 7, vars=[x])._sympy_()
    assert converted == sympy.ConditionSet(s, s**2 > 7, sympy.S.Integers)


def test_sagemath_converts_with_its_own_converter(monkeypatch):
    import sympy_bela.sage

    monkeypatch.setattr(sympy_bela.sage, "to_sage", None)
    assert bool((s**2 + 3)._sage_() == x**2 + 3)
    assert bool(SR(s + 1) == x + 1)
    assert bool(2 * x - s == x)


def test_undefined_functions():
    g = sympy.Function("g")
    assert g._sage_() == function("g")
    assert g(s)._sage_() == function("g")(x)
    assert SR(g(s) + 3) == function("g")(x) + 3
    assert SR(g(s).diff(s)) == function("g")(x).diff(x)
    assert (function("f")(x) + 7)._sympy_()._sage_() == function("f")(x) + 7
