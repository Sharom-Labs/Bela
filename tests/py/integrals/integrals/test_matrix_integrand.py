"""Integral of an explicit matrix: elementwise, as Integral.doit does in
SymPy, definite and indefinite: against SymPy."""

import pytest
import sympy
import sympy_bela.sympy as sympy_bela
from module_namespace import public

CASES = [
    "integrate(Matrix([x*t, y, z]), t)",
    "Integral(Matrix([x*t, y, z]), t).doit()",
    "integrate(Matrix([[x, 1], [2, x]]), x)",
    "integrate(Matrix([x, 1]), (x, 0, 1))",
    "type(integrate(Matrix([x, 1]), x)).__name__",
]


def run(M, src):
    ns = public(M)
    ns.update(dict(zip("xyzt", M.symbols("x y z t"))))
    try:
        r = eval(src, ns)
        return r if isinstance(r, str) else M.srepr(r)
    except Exception as e:  # noqa: BLE001 - compare the error
        return f"ERR {type(e).__name__}"


@pytest.mark.parametrize("src", CASES)
def test_matrix_integrand(src):
    assert run(sympy_bela, src) == run(sympy, src)
