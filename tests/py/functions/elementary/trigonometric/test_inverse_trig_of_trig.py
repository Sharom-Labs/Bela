"""An inverse trigonometric function of its trigonometric function reduces
the angle with Mod, exactly however large the angle (SymPy's
``ang %= 2*pi``), and compares with pi at full precision."""

import pytest
import sympy
import sympy_bela.sympy as sympy_bela

CASES = [
    "acos(sin(2**64 + 1))",
    "asin(sin(2**64 + 1))",
    "atan(tan(2**64 + 1))",
    "acos(cos(2**64 + 1))",
    "asin(cos(2**64 + 1))",
    "acot(cot(2**64 + 1))",
    "asec(sec(2**64 + 1))",
    "acsc(csc(2**64 + 1))",
    "acos(sin(10**30 + 1))",
    "asin(sin(Rational(10**20, 3)))",
    "N(acos(sin(2**64 + 1)), 30)",
    "limit(acos(sin(2**64 + 1)), x, -oo)",
    "log(exp(I*(2**64 + 1)))",
    "log(exp(3 + I*(10**25 + 3)))",
    "asin(sin(5))",
    "acos(cos(-7))",
    "atan(tan(Rational(9, 2)))",
    "acot(cot(-10))",
    "asin(sin(pi/7 + 100*pi))",
    "log(exp(7*I))",
]


def run(M, src):
    ns = dict(vars(M))
    ns["x"] = M.Symbol("x")
    try:
        return M.srepr(eval(src, ns))
    except Exception as e:  # noqa: BLE001
        return f"ERR {type(e).__name__}"


@pytest.mark.parametrize("src", CASES)
def test_same_as_sympy(src):
    assert run(sympy_bela, src) == run(sympy, src)
