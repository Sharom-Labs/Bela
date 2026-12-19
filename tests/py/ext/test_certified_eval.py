import pytest
import sympy
import sympy_bela.sympy as sympy_bela


@pytest.mark.parametrize(
    "text",
    [
        "pi",
        "E",
        "sqrt(2)",
        "sin(1)",
        "log(2)",
        "atan(2)",
        "exp(pi*sqrt(163))-262537412640768744",
    ],
)
@pytest.mark.parametrize("digits", [15, 30])
def test_sympy_dialect_evalf_and_N_are_unchanged(text, digits):
    expression = sympy_bela.sympify(text)
    reference = sympy.sympify(text)
    before = (str(expression.evalf(digits)), str(sympy_bela.N(expression, digits)))
    assert before == (str(reference.evalf(digits)), str(sympy.N(reference, digits)))
