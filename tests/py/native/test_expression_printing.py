from sympy_bela import sympy as sp


def test_unicode_roots_and_symbols_do_not_change_dialect_output():
    alpha = sp.Symbol("alpha_1")
    assert str(sp.pi * sp.sqrt(2)) == "sqrt(2)*pi"
    assert str(alpha**2) == "alpha_1**2"


def test_latex_marks_the_base_of_an_exponential():
    assert sp.latex(sp.exp(sp.Symbol("e"))) == "e^{e}"
