"""Parallel polynomial construction rejects Piecewise generators, unlike Poly."""

import pytest
import sympy
import sympy_bela.sympy as sympy_bela
from module_namespace import public


@pytest.mark.parametrize(
    "form",
    [
        "gcd(z*P,z**2)",
        "lcm(z*P,z**2)",
        "gcd(P,Float('1.5'))",
        "gcd(Float(1),y*P)",
        "parallel_poly_from_expr([P,Float(1)])",
        "Poly(P)",
        "Poly(P,x)",
        "gcd(z*P,z**2,z)",
        "Mod(z*P,z**2)",
        "Mod(2*P,-2/pi)",
        "Mod(P,Float('1.5',60))",
        "Mod(Float(1),y*P)",
        "Mod(2,Float('-2.5')+P)",
        "Mod(x+Float('3.14159',60),P)",
    ],
)
@pytest.mark.parametrize(
    "piecewise",
    [
        "Piecewise((0,x),(1,True))",
        "Piecewise((x,x),(0,True))",
        "Piecewise((2,x),(0,True))",
    ],
)
def test_parallel_piecewise_generators(form, piecewise):
    def run(module):
        env = public(module)
        env.update(zip("xyz", module.symbols("x y z")))
        try:
            env["P"] = eval(piecewise, env)
            value = eval(form, env)
            if isinstance(value, tuple):
                return "ok", repr(value)
            return "ok", module.srepr(value)
        except NameError:
            raise
        except Exception as error:  # noqa: BLE001 - compare the error
            return "err", type(error).__name__, str(error)

    assert run(sympy_bela) == run(sympy), (form, piecewise)
