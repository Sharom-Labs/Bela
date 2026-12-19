"""Master #30344 fixes sort keys, not NaN's numeric comparisons."""

import pytest
import sympy
import sympy_bela.sympy as sympy_bela
from module_namespace import public
from nan_sort_adoptions import PRINT_EXPECTATIONS


@pytest.mark.parametrize(
    "expression",
    [
        "FiniteSet(nan,Float('0.0'))",
        "FiniteSet(Float('1.0'),nan)",
        "FiniteSet(Float('-1.0',30),nan,x)",
        "FiniteSet(nan)",
        "FiniteSet(nan,x)",
        "FiniteSet(Float('0.0'),x)",
        "FiniteSet(nan,0)",
        "FiniteSet(nan,oo)",
    ],
)
@pytest.mark.parametrize("printer", ["str", "latex", "srepr", "pretty"])
def test_nan_sort_keys(expression, printer):
    def run(module):
        ns = public(module)
        ns.update(x=module.Symbol("x"), str=str)
        try:
            return ns[printer](eval(expression, ns))
        except NameError:
            raise
        except Exception as error:  # noqa: BLE001 - compare the error
            return type(error).__name__, str(error)

    expected = run(sympy)
    if (expression, printer) in PRINT_EXPECTATIONS:
        assert expected == ("TypeError", "Invalid NaN comparison")
        expected = PRINT_EXPECTATIONS[expression, printer]
    assert run(sympy_bela) == expected


def test_pretty_nan_addends_do_not_make_ordering_comparisons():
    x = sympy_bela.symbols("x")
    nan, oo, I = sympy_bela.nan, sympy_bela.oo, sympy_bela.I

    def held(*args):
        return sympy_bela.Add(*args, evaluate=False)

    assert sympy_bela.pretty(held(nan, x), use_unicode=False) == "x + nan"
    assert sympy_bela.pretty(held(nan, 3 * I), use_unicode=False) == "nan + 3*I"
    assert sympy_bela.pretty(held(nan, x, -oo), use_unicode=False) == "x - oo + nan"
