"""``core.evalf.pure_complex`` against SymPy."""

import pytest
import sympy as sp
import sympy_bela.sympy as sr
from sympy.core.evalf import pure_complex as reference
from sympy_bela.sympy.core.evalf import pure_complex as actual


def result(call):
    try:
        return ("ok", str(call()))
    except Exception as e:  # noqa: BLE001 -- reference error comparison
        return (type(e).__name__, str(e))


@pytest.mark.parametrize(
    "text",
    [
        "I",
        "2+3*I",
        "3.0+2.5*I",
        "-5*I",
        "3",
        "sqrt(2)",
        "x",
        "I*x",
        "I*pi",
        "oo",
        "nan",
        "zoo",
        "True",
        "Tuple(1,2)",
        "FiniteSet(1,2)",
    ],
)
@pytest.mark.parametrize("real", [False, True])
def test_reference(text, real):
    assert result(lambda: actual(sr.sympify(text), real)) == result(
        lambda: reference(sp.sympify(text), real)
    )
