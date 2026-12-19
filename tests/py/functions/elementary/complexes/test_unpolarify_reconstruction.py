"""Unpolarify re-evaluates constructors even in expressions without polar nodes."""

import pytest
import sympy
import sympy_bela.sympy as sympy_bela
from module_namespace import public


@pytest.mark.parametrize(
    "source",
    [
        "Ci(tan(1)*2*(x+1))",
        "Si((x+1)*(B/2))",
        "besselj(Abs(p/x),1)",
        'besselj(-x**Float("-0.0",60),x)',
        "besselj(0,-1+Rational(1,2)**x)",
        "arg(besselj(-1-x,x))",
        "Ci(1/zeta(0,I))",
        "Ci(sqrt(I*4*2))",
        "Si(polygamma(2,1)*(1-x))",
        "unpolarify(Abs(1/x,evaluate=False))",
        "unpolarify(Mul(2,x+1,evaluate=False))",
        "unpolarify(Add(x,x,evaluate=False))",
        "unpolarify(Abs(1/x,evaluate=False),exponents_only=True)",
        "unpolarify(Mul(2,x+1,evaluate=False),exponents_only=True)",
        "unpolarify(Abs(exp_polar(x),evaluate=False))",
        "unpolarify(exp_polar(x))",
        "unpolarify(x**exp_polar(0))",
        "unpolarify(sin(polar_lift(x)))",
        "unpolarify((polar_lift(x))**Rational(1,2))",
    ],
)
def test_unpolarify_reconstruction(source):
    def run(module):
        env = public(module)
        env.update(
            x=module.Symbol("x"),
            p=module.Symbol("p", positive=True),
            B=module.Symbol("B", commutative=False),
        )
        try:
            return "ok", module.srepr(eval(source, env))
        except NameError:
            raise
        except Exception as error:  # noqa: BLE001 - compare the error
            return "err", type(error).__name__, str(error)

    assert run(sympy_bela) == run(sympy), source
