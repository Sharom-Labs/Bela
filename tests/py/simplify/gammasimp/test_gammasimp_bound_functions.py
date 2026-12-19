"""Mask free function atoms, not functions of bound variables."""

import pytest
import sympy
import sympy_bela.sympy as sympy_bela
from module_namespace import public


@pytest.mark.parametrize(
    "source",
    [
        "gammasimp(gamma(y)*Subs(sin(x)*gamma(x+1)/gamma(x),x,y))",
        "gammasimp(gamma(y)*Integral(sin(x)*gamma(x+1)/gamma(x),(x,0,y)))",
        "gammasimp(gamma(y)*Sum(sin(x)*gamma(x+1)/gamma(x),(x,1,3)))",
        "gammasimp(gamma(y)*Lambda(x,sin(x)*gamma(x+1)/gamma(x)))",
        "gammasimp(Subs(gamma(x+1)/gamma(x),x,y))",
        "gammasimp(gamma(y)*sin(y)*Subs(sin(x),x,y))",
        "simplify(diff(besselk(factorial(y),0),y))",
        "besselk(factorial(y),0).is_constant()",
        "solve(besselk(factorial(y),0),x)",
    ],
)
def test_gammasimp_bound_functions(source):
    def outcome(module):
        ns = public(module)
        ns.update(zip("xy", module.symbols("x y")))
        try:
            result = eval(source, ns)
            return "ok", module.srepr(result)
        except Exception as error:  # noqa: BLE001 - compare the error
            return "err", type(error).__name__, str(error)

    assert outcome(sympy_bela) == outcome(sympy)


@pytest.mark.parametrize(
    "name", ["besselj", "bessely", "besseli", "besselk", "hankel1", "hankel2"]
)
def test_gammasimp_bessel_order_derivatives(name):
    def outcome(module):
        y, z = module.symbols("y z")
        derivative = module.diff(getattr(module, name)(module.factorial(y), z), y)
        return module.srepr(module.simplify(derivative))

    assert outcome(sympy_bela) == outcome(sympy)
