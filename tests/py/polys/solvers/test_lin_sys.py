"""``solve_lin_sys`` of ring elements against SymPy's."""

import importlib

import pytest
from compat_imports import import_compat

CASES = [
    "solve_lin_sys([x + y - 1, x - y + z], R)",
    "solve_lin_sys([x + y - 1, x - y + z], R, _raw=False)",
    "solve_lin_sys([x + y - 1, x - y, z - 2], R)",
    "solve_lin_sys([x - 1, x - 2], R)",
    "solve_lin_sys([x + y, y + z, x - z], R)",
    "solve_lin_sys([x*y - 1], R)",
    "eqs_to_matrix([{x: QQ(1), y: QQ(2)}], [QQ(3)], [x, y], QQ).to_Matrix()",
]


def run(name, src):
    M = import_compat(name)
    rings = importlib.import_module(name + ".polys.rings")
    solvers = importlib.import_module(name + ".polys.solvers")
    R, x, y, z = rings.ring("x,y,z", M.QQ)
    ns = {"R": R, "x": x, "y": y, "z": z, "QQ": M.QQ}
    ns.update(solve_lin_sys=solvers.solve_lin_sys, eqs_to_matrix=solvers.eqs_to_matrix)
    try:
        r = eval(src, ns)
    except Exception as e:  # noqa: BLE001 - compare the error
        return ("error", type(e).__name__, str(e))
    if isinstance(r, dict):
        return sorted((str(k), str(v)) for k, v in r.items())
    return str(r)


@pytest.mark.parametrize("src", CASES)
def test_same_as_sympy(src):
    assert run("sympy_bela", src) == run("sympy", src)
