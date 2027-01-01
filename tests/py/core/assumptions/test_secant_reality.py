"""Whether a secant is real, where its cosine is another function."""

import sympy_bela.sympy as sp

x = sp.Symbol("x")
y = sp.Symbol("y", real=True)


def test_secant_of_an_imaginary_multiple():
    assert sp.sech(x).rewrite(sp.sec).is_extended_real is None
    # cosh(y) >= 1, so its reciprocal is real.
    assert sp.sec(sp.I * y, evaluate=False).is_extended_real is True


def test_rewriting_a_power_of_a_sum():
    secant = sp.sec(sp.I * x, evaluate=False)
    assert ((x + sp.sech(x)) ** 3).rewrite(sp.sec) == (x + secant) ** 3


def test_secant_of_an_inverse_cosine():
    p = sp.Symbol("p", positive=True)
    assert sp.sec(sp.acos(x), evaluate=False).is_extended_real is None
    assert sp.sec(sp.acos(p), evaluate=False).is_extended_real is True
