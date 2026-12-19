"""Function-level poly expands polynomial factors, unlike the Poly constructor."""

import pytest
import sympy
import sympy_bela.sympy as sympy_bela
from module_namespace import public


@pytest.mark.parametrize(
    "source",
    [
        "poly((-2*r-1)/r+1/r,r)",
        "Poly((-2*r-1)/r+1/r,r)",
        "poly((-2*r-1)/r+1/r,r,expand=True)",
        "poly(x*(x**2+x-1)**2)",
        "poly((x+y)**2*(z+1)+3)",
        'poly((x+y)**2*(z+1)+3,wrt="z")',
        "poly((x+y)**2*(z+1)+3,z,y,x)",
        "poly((x+1)**2/2+x/3,x)",
        'poly((x+1)**2+2,x,domain="QQ")',
        "poly(Poly(x,x),x)",
    ],
)
def test_efficient_poly(source):
    def outcome(module):
        ns = public(module)
        ns.update(zip("xyz", module.symbols("x y z")))
        ns["r"] = module.Symbol("r", real=True)
        try:
            return "ok", module.srepr(eval(source, ns))
        except Exception as error:  # noqa: BLE001 - compare the error
            return "err", type(error).__name__, str(error)

    assert outcome(sympy_bela) == outcome(sympy)
