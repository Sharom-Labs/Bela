"""``global_parameters.exp_is_pow`` (``exp(x)`` as ``Pow(E, x)``) and
``distribute`` against SymPy."""

import importlib

import pytest
import sympy
import sympy_bela.sympy as sympy_bela
from module_namespace import public

CASES = [
    "exp(x)",
    "exp(3*I*pi)",
    "exp(I*pi*Rational(7, 3))",
    "exp(x + log(y))",
    "exp(x + 2)",
    "exp(x)*exp(y)",
    "E**(x + y)",
    "log(exp(x))",
    "exp(x).diff(x)",
    "exp(x**2).diff(x)",
    "exp(x).series(x, 0, 4)",
    "exp(sin(x)).series(x, 0, 3)",
    "exp(x).taylor_term(3, x)",
    "exp(r).is_positive",
    "exp(I*r).is_real",
    "exp(x).has(exp)",
    "isinstance(exp(x), exp)",
    "(y**(5 + 6*I)).rewrite(exp)",
    "(7**x).rewrite(exp)",
    "exp(x).rewrite(sin)",
    "exp(x).rewrite(cos)",
    "exp(r).as_real_imag()",
    "re(exp(x))",
    "im(exp(I*r))",
    "ask(Q.complex(exp(x)))",
    "ask(Q.real(exp(x)), Q.real(x))",
    "ask(Q.positive(exp(x*pi*I)), Q.even(x))",
    "ask(Q.imaginary(exp(x*pi*I/2)), Q.odd(x))",
    "ask(Q.rational(exp(x)), Q.rational(x) & Q.nonzero(x))",
    "ask(Q.algebraic(exp(x)), Q.algebraic(x) & Q.nonzero(x))",
    "ask(Q.finite(exp(x)), Q.finite(x))",
    "ask(Q.negative(exp(x)), Q.real(x))",
    "periodicity(exp(sin(x)), x)",
    "periodicity(exp(pi*I*(x/4 + S.Half/2)), x)",
    "str(exp(x))",
    "latex(exp(x))",
    "srepr(exp(-x))",
    "exp(x, evaluate=False)",
    "simplify(exp(x)*exp(y))",
    "powsimp(exp(x)*exp(y))",
]


def run(M, c, flag, on):
    params = importlib.import_module(M.__name__ + ".core.parameters")
    ns = public(M)
    ns.update(
        x=M.Symbol("x"),
        y=M.Symbol("y"),
        r=M.Symbol("r", real=True),
        an=M.Symbol("an", algebraic=True, nonzero=True),
        rn=M.Symbol("rn", rational=True, nonzero=True),
    )
    try:
        with getattr(params, flag)(on):
            v = eval(c, ns)
            if isinstance(v, tuple):
                return repr(tuple(M.srepr(a) for a in v))
            if isinstance(v, type):
                return v.__name__
            if isinstance(v, (bool, type(None), str)):
                return repr(v)
            return M.srepr(v) + " | " + str(v)
    except Exception as e:  # noqa: BLE001 - compare the error
        return f"ERR {type(e).__name__}"


@pytest.mark.parametrize("on", [True, False])
@pytest.mark.parametrize("src", CASES)
def test_exp_is_pow(src, on):
    if src == "ask(Q.complex(exp(x)))":
        # docs/known-differences/ask-ignores-zero-and-infinite-operands.md:
        # a plain symbol can be +oo, where exp is not finite complex.
        # Verify the corrected answer in both representations.
        expected = "None"
    else:
        expected = run(sympy, src, "_exp_is_pow", on)
    assert run(sympy_bela, src, "_exp_is_pow", on) == expected


DISTRIBUTE = [
    "2*(x + 1)",
    "-(x + y)",
    "3*(x + y)*2",
    "Rational(1, 2)*(x + 2)",
    "2*(x + 1) + x",
    "x*(x + 1)",
]


@pytest.mark.parametrize("src", DISTRIBUTE)
def test_distribute(src):
    assert run(sympy_bela, src, "distribute", False) == run(sympy, src, "distribute", False)


def test_global_parameters():
    from sympy_bela.sympy.core.parameters import _exp_is_pow, distribute, global_parameters

    assert global_parameters.exp_is_pow is False
    with _exp_is_pow(True):
        assert global_parameters.exp_is_pow is True
    with distribute(False):
        assert global_parameters.distribute is False
    assert global_parameters.distribute is True
    assert global_parameters.evaluate is True
