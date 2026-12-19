"""Conjugation follows class hooks, including deliberately unevaluated results."""

import pytest
import sympy
import sympy_bela.sympy as sympy_bela
from module_namespace import public


@pytest.mark.parametrize(
    "argument",
    ["x", "q", "r", "p", "-p", "I", "1+I", "-1", "0", "oo", "-oo", "zoo", "nan"],
)
@pytest.mark.parametrize(
    "function",
    [
        "exp_polar(A)",
        "sinc(A)",
        "besselj(0,A)",
        "bessely(0,A)",
        "besseli(0,A)",
        "besselk(0,A)",
        "hankel1(0,A)",
        "hankel2(0,A)",
        "jn(0,A)",
        "yn(0,A)",
        "besselj(x,A)",
        "besseli(x,A)",
    ],
)
def test_conjugate_hooks(argument, function):
    def run(module):
        env = public(module)
        env.update(
            x=module.Symbol("x"),
            q=module.Symbol("q", rational=True),
            r=module.Symbol("r", real=True),
            p=module.Symbol("p", positive=True),
        )
        try:
            env["A"] = eval(argument, env)
            value = eval(function, env)
            return "ok", module.srepr(module.conjugate(value))
        except NameError:
            raise
        except Exception as error:  # noqa: BLE001 - compare the error
            return "err", type(error).__name__, str(error)

    assert run(sympy_bela) == run(sympy), (argument, function)
