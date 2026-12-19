"""Numeric term conversion uses real/imaginary parts, including NaNs."""

import pytest
import sympy
import sympy_bela.sympy as sympy_bela
from module_namespace import public


@pytest.mark.parametrize(
    "source",
    [
        "erfi(zoo)",
        "7+3*erfi(zoo)",
        "2+5*erf(zoo)",
        "3+4*I",
        "pi+E*I",
        "sin(1)+cos(1)*I",
        "I*erfi(zoo)",
        "2+I*erfi(zoo)",
        "(1+I)*erf(zoo)",
        "erfi(zoo)**2",
    ],
)
def test_complex_conversion(source):
    def run(M):
        try:
            z = complex(eval(source, public(M)))
            return repr(z.real), repr(z.imag)
        except Exception as error:  # noqa: BLE001
            return type(error).__name__, str(error)

    assert run(sympy_bela) == run(sympy)


@pytest.mark.parametrize("method", ["srepr", "as_ordered_terms", "as_terms"])
def test_cardano_numeric_term_order(method):
    def run(M):
        a = M.Matrix([[0, 1, 2], [M.erfi(M.zoo), -1, 0], [1, -1, 0]])
        vals = []
        for r in a.eigenvals():
            value = r if method == "srepr" else getattr(r, method)()
            vals.append(M.srepr(value))
        return sorted(vals)

    assert run(sympy_bela) == run(sympy)
