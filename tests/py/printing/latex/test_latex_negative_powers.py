"""LaTeX of held negative powers and folded reciprocals: the reciprocal
format adopted from SymPy master (#28696), which never re-enters the Mul
printer."""

import pytest
from sympy_bela.sympy import I, Pow, Rational, latex, symbols


@pytest.mark.parametrize(
    ("expr", "expected"),
    [
        (Pow(I, -4, evaluate=False), r"\frac{1}{i^{4}}"),
        (Pow(3, -2, evaluate=False), r"\frac{1}{3^{2}}"),
        (Pow(Rational(1, 3), -1, evaluate=False), r"\frac{1}{\frac{1}{3}}"),
        (Pow(Rational(1, 3), -2, evaluate=False), r"\frac{1}{(\frac{1}{3})^{2}}"),
    ],
)
def test_latex_negative_power_does_not_reenter_mul(expr, expected):
    assert latex(expr) == expected


def test_latex_folded_reciprocal_keeps_sum_parentheses():
    x, y = symbols("x y")
    assert latex((x + y) ** -1, fold_short_frac=True) == r"1 / \left(x + y\right)"
