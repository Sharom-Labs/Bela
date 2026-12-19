"""Incomplete gamma finite sums use Python's strict range index protocol."""

import pytest
import sympy
import sympy_bela.sympy as sympy_bela
from module_namespace import public


# SymPy 1.14 gives lowergamma(a, 0) = 0 for every a; near 0 it behaves like
# x**a/a, with poles at a = 0, -1, ..., so for re(a) <= 0 (a != 0 imaginary
# aside) the value is zoo. Those cases are compared with SymPy on zoo
# (docs/known-differences/constructors-give-wrong-values-at-exceptional-numbers.md).
POLE_AT_ZERO = {"Float('-0.0',5)", "Float('0.0',60)", "0", "-1", "Rational(-1,2)"}


@pytest.mark.parametrize("function", ["lowergamma", "uppergamma"])
@pytest.mark.parametrize(
    "degree",
    [
        "Float('-0.0',5)",
        "Float('0.0',60)",
        "0",
        "1",
        "2",
        "-1",
        "Rational(1,2)",
        "Rational(-1,2)",
        "Rational(5,2)",
        "Float('0.5')",
        "Float('2.0')",
    ],
)
@pytest.mark.parametrize("argument", ["0", "1", "-1", "x", "oo", "-oo", "nan", "zoo"])
def test_incomplete_gamma_range(function, degree, argument):
    original = f"{function}({degree},{argument})"
    source = original
    if function == "lowergamma" and argument == "0" and degree in POLE_AT_ZERO:
        source = "zoo"

    def run(module, text=None):
        ns = public(module)
        ns["x"] = module.Symbol("x")
        try:
            return module.srepr(eval(text or source, ns))
        except NameError:
            raise
        except Exception as error:  # noqa: BLE001 - compare the error
            return type(error).__name__, str(error)

    assert run(sympy_bela, original) == run(sympy)
