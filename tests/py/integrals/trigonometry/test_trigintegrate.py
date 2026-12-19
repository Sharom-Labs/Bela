"""sympy.integrals.trigonometry.trigintegrate called directly, with each
conds mode: against SymPy."""

import pytest
import sympy
import sympy.integrals.trigonometry
import sympy_bela.sympy as sympy_bela
import sympy_bela.sympy.integrals.trigonometry as _bela_sympy_integrals_trigonometry  # noqa: F401 - load the submodule
from module_namespace import public

CASES = [
    ("sin(y*x)**2", "none"),
    ("cos(y*x)**3*sin(y*x)**2", "piecewise"),
    ("sin(x)**4/cos(x)**2", "piecewise"),
    ("tan(x)", "piecewise"),
    ("sin(x)**-3", "piecewise"),
    ("sin(x)*cos(x)", "separate"),
]


def run(M, src, conds):
    ns = public(M)
    x, y = M.symbols("x y")
    ns.update(x=x, y=y)
    try:
        r = M.integrals.trigonometry.trigintegrate(eval(src, ns), x, conds=conds)
        return None if r is None else M.srepr(r)
    except Exception as e:  # noqa: BLE001 - compare the error
        return f"ERR {type(e).__name__}"


@pytest.mark.parametrize(("src", "conds"), CASES)
def test_trigintegrate(src, conds):
    assert run(sympy_bela, src, conds) == run(sympy, src, conds)
