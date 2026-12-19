"""B-splines and spline interpolation against SymPy."""

import pytest
import sympy
import sympy_bela.sympy as sympy_bela
from module_namespace import public

CASES = [
    "bspline_basis_set(2, [0, Rational(1, 2), 1, 3], x)",
    "bspline_basis_set(1, [0.0, 0.5, 1.5], x)",
    "bspline_basis_set(1, [i*D for i in range(4)], x)",
    "bspline_basis(2, range(5), 1, x)",
    "bspline_basis(3, range(5), 1, x)",
    "bspline_basis(-1, range(5), 0, x)",
    "bspline_basis_set(5, range(5), x)",
    "interpolating_spline(1, x, [-5, 2, 3, 4, 7], [-10, -2, 2, 4, 7])",
    "interpolating_spline(0, x, [1, 2], [3, 4])",
    "interpolating_spline(1, x, [1, 2], [3])",
    "interpolating_spline(3, x, [1, 2], [3, 4])",
    "interpolating_spline(1, x, [2, 1], [3, 4])",
]


def run(M, c):
    ns = public(M)
    ns.update(x=M.Symbol("x"), D=M.Symbol("D", positive=True))
    try:
        v = eval(c, ns)
    except Exception as e:  # noqa: BLE001 - compare the error
        return f"ERR {type(e).__name__}: {e}"
    if isinstance(v, list):
        return repr([M.srepr(a) for a in v])
    return M.srepr(v)


@pytest.mark.parametrize("src", CASES)
def test_same_as_sympy(src):
    assert run(sympy_bela, src) == run(sympy, src)


def test_bspline_requires_hashable_knots():
    for lib in (sympy_bela, sympy):
        with pytest.raises(TypeError, match="unhashable type"):
            lib.bspline_basis(1, [0, 1, 2, 3], 0, lib.Symbol("x"))
