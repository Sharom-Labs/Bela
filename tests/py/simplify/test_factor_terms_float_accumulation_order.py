"""Recursive factor results retain order until GCD term accumulation."""

import pytest
import sympy
import sympy_bela.sympy as sympy_bela
from core_adoption_expectations import adopted_expected, load_adoptions

DIGIT_ADOPTIONS = load_adoptions("evalf_digits_adoptions.json")
FRESNEL = "fresnels(Float('2.0e+10'))"


@pytest.mark.parametrize("decimal", ["0.2", "0.3", "0.49999999998776318", "1.1", "1.3"])
@pytest.mark.parametrize("method", ["factor_terms", "cancel", "simplify"])
def test_recursive_float_factor_accumulation(decimal, method):
    def run(M):
        x = M.Symbol("x")
        y = M.conjugate(x)
        f = M.Float(decimal)
        a = f**2 + 1
        b = a + 2
        c = 2 * a
        e = (
            -a * x * (-x * y - b) * y
            - x * (2 * x * y - (x + f) * (y + f) + c) * y
            - (f * x * (x + f) + 2 * x) * y
            - f * (f * x * (x * y + a) + x * (y + f)) * y
        )
        return M.srepr(getattr(M, method)(e))

    assert run(sympy_bela) == run(sympy)


@pytest.mark.parametrize("method", ["charpoly", "singular_values"])
def test_fresnel_gram_coefficients(method):
    def run(M):
        x = M.Symbol("x")
        s = M.fresnels(M.Float("2.0e+10"))
        if M is sympy:
            # SymPy's value is wrong from the 11th digit: give it the adopted one.
            s = M.sympify(adopted_expected(DIGIT_ADOPTIONS, FRESNEL, M.srepr(s)))
        a = M.Matrix([[0, x, 1], [x, s, 1], [0, -1, 0]])
        if method == "charpoly":
            value = (a.H * a).charpoly().all_coeffs()
        else:
            value = a.singular_values()
        return M.srepr(value)

    assert run(sympy_bela) == run(sympy)
