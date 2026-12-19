"""Trig's _pi_coeff uses Expr.coeff and re-evaluates the residual product."""

import pytest
import sympy
import sympy_bela.sympy as sympy_bela
from module_namespace import public


@pytest.mark.parametrize("function", ["sin", "cos", "tan", "cot", "sec", "csc"])
@pytest.mark.parametrize(
    "argument",
    [
        "pi*(pi-1)/2",
        "pi*(1+I*pi)/2",
        "pi*(x+1)/2",
        "pi*(x-1)/3",
        'pi*(x+1)*Float("0.5")',
        "pi*x/2",
        "pi**2*x",
        "pi**2*(x+1)/2",
        "2*pi",
        'pi*Float("0.25")',
        "pi/3",
        "pi*n/2",
    ],
)
def test_trig_pi_coefficient_reconstruction(function, argument):
    def run(module):
        env = public(module)
        env.update(x=module.Symbol("x"), n=module.Symbol("n", integer=True))
        try:
            value = eval(argument, env)
            return "ok", module.srepr(getattr(module, function)(value))
        except NameError:
            raise
        except Exception as error:  # noqa: BLE001 - compare the error
            return "err", type(error).__name__, str(error)

    assert run(sympy_bela) == run(sympy), (function, argument)


@pytest.mark.parametrize(
    "source",
    [
        "chebyshevt(pi-1,0)",
        "chebyshevt(acosh(-1)+1,0)",
        "chebyshevu(pi-1,0)",
        "chebyshevu(acosh(-1)+1,0)",
    ],
)
def test_chebyshev_at_zero_pi_coefficient(source):
    assert sympy_bela.srepr(eval(source, public(sympy_bela))) == sympy.srepr(
        eval(source, public(sympy))
    )
