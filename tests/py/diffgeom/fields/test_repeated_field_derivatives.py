"""Applying a base vector field twice to the same field gives identical
chain-rule Subs, as SymPy's per-CoordSystem dummy and cached _subs do."""

import importlib

import pytest
import sympy
import sympy_bela.sympy as sympy_bela


@pytest.mark.parametrize(
    "src",
    [
        "R2.e_x(R2.x*f(R2.x)).subs(R2.e_x(f(R2.x)), 7)",
        "R2.e_y(R2.y**2*f(R2.y)).subs(R2.e_y(f(R2.y)), 7)",
        "R2.e_x(R2.x*f(R2.x)) - R2.x*R2.e_x(f(R2.x))",
        "R2_p.e_r(R2_p.r*f(R2_p.r)).subs(R2_p.e_r(f(R2_p.r)), 7)",
        "Derivative(f(g(x)), g(x)).subs(g(x), pi) == Derivative(f(g(x)), g(x)).subs(g(x), pi)",
        "Derivative(f(g(x)), g(x)).subs(g(x), pi).args == Derivative(f(g(x)), g(x)).subs(g(x), pi).args",
    ],
)
def test_repeated_field_derivatives(src):
    def run(module):
        rn = importlib.import_module(module.__name__ + ".diffgeom.rn")
        ns = vars(module).copy()
        ns.update(
            R2=rn.R2,
            R2_p=rn.R2_p,
            x=module.Symbol("x"),
            f=module.Function("_#_0"),
            g=module.Function("g"),
        )
        return str(eval(src, ns))

    assert run(sympy_bela) == run(sympy)
