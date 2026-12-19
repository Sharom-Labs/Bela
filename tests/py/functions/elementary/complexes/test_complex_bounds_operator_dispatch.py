"""Complex decomposition preserves overloaded arithmetic and nested products."""

import pytest
import sympy
import sympy_bela.sympy as sympy_bela
from module_namespace import public
from verified_sympy_bugs import corrected

CASES = [
    "sin(-oo)*x*x",
    "sec(oo)/0",
    "(x+tan(-oo))*(1+x)",
    "x/tan(-oo)",
    "cos(I-oo)",
    "sin(I-oo)",
    "cos(I+oo)",
    "sin(I+oo)",
    "AccumBounds(-1,1)*x",
    "AccumBounds(0,oo)*x",
    "AccumBounds(-oo,0)*x",
    "AccumBounds(-oo,oo)*x",
    "AccumBounds(-1,1)*I*x",
    "AccumBounds(-1,1)*(x+I)",
    "AccumBounds(-1,1)*(1+x)*(1+I*x)",
    "AccumBounds(-1,1)*Mul(2,re(x),im(x),evaluate=False)",
    "AccumBounds(-1,1)*A*I",
    "(x+1)*(x+2*I)",
    'Float("0.25")*x*(1+I)',
    "sin(2+I)",
    "cos(2+I)",
    "sin(r+I*x)",
    "cos(r+I*x)",
]


@pytest.mark.parametrize("source", CASES)
@pytest.mark.parametrize("deep", [False, True])
def test_complex_bounds_operator_dispatch(source, deep):
    def run(module):
        ns = public(module)
        ns.update(
            x=module.Symbol("x"),
            r=module.Symbol("r", real=True),
            A=module.Symbol("A", commutative=False),
        )
        try:
            e = eval(source, ns)
            return "ok", [module.srepr(p) for p in e.as_real_imag(deep=deep)]
        except Exception as error:  # noqa: BLE001 - compare the error
            return "err", type(error).__name__

    assert run(sympy_bela) == corrected(
        ("bounds.scalar-complex", source, deep), run(sympy)
    ), (source, deep)
