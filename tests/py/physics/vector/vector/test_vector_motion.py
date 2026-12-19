"""Exact source kinematic-equation tables and boundary-condition integration."""

import importlib

import pytest
import sympy
import sympy_bela.sympy as sympy_bela

ORDERS = (
    "123",
    "231",
    "312",
    "132",
    "213",
    "321",
    "121",
    "131",
    "212",
    "232",
    "313",
    "323",
)
CODES = [
    f"kinematic_equations([u1,u2,u3],[q1,q2,q3],{kind!r},{order!r})"
    for kind in ("body", "space")
    for order in ORDERS
] + [
    'kinematic_equations([0,0,0],[q1,q2,q3],"body","123")',
    'kinematic_equations([u1,u2,u3],[q1,q2,q3],"body","1")',
    'kinematic_equations([u1,u2,u3],[q1,q2,q3],"body","")',
    'kinematic_equations([u1,u2,u3],[q1,q2,q3],"body","111")',
    'kinematic_equations([u1,u2,u3],[q1,q2,q3],"SPACE","xyz")',
    'kinematic_equations([u1,u2,u3],[q0,q1,q2,q3],"quaternion")',
    'kinematic_equations((u1,u2,u3),[q0,q1,q2,q3],"quaternion")',
    'kinematic_equations([u1,u2,u3],[q0,q1,q2,q3],"quaternion",123)',
    'kinematic_equations([u1,u2,u3],[q1,q2,q3],"quaternion")',
    'kinematic_equations(u1,[q1,q2,q3],"body",123)',
    'kinematic_equations([u1],[q1,q2,q3],"body",123)',
    'kinematic_equations([u1,u2,u3],q1,"body",123)',
    'kinematic_equations([u1,u2,u3],[q1,q2],"body",123)',
    'kinematic_equations([u1,u2,u3],[q1,q2,q3],"other")',
    'kinematic_equations([u1,u2,u3],[q1,q2,q3],"body","xyz")',
    'kinematic_equations([0,0,0],[1,2,3],"body","123")',
    'kinematic_equations((1,2,3),(1,2,3),"space","321")',
    'kinematic_equations((1,2,3),(1,2,3,4),"quaternion","")',
    'kinematic_equations([1,2,3],[1,2,3],"BODY","XYZ")',
    "get_motion_params(N)",
    "get_motion_params(N,unknown=123)",
    "get_motion_params(N,position=t**3*N.x)",
    "get_motion_params(N,position=q1*N.x+q2*N.y)",
    "get_motion_params(N,velocity=t*N.x)",
    "get_motion_params(N,velocity=t*N.x,position=N.y,timevalue1=2)",
    "get_motion_params(N,acceleration=3*N.x)",
    "get_motion_params(N,acceleration=3*N.x,velocity=N.y,position=N.z)",
    "get_motion_params(N,acceleration=t*N.x,velocity=2*N.x,position=3*N.y,timevalue1=1,timevalue2=2)",
    "get_motion_params(N,acceleration=Vector(0),velocity=N.y)",
    "get_motion_params(N,velocity=Vector(0),position=N.z)",
    "get_motion_params(N,position=0)",
    "get_motion_params(N,velocity=0)",
    "get_motion_params(N,acceleration=0)",
    "get_motion_params(4)",
]


def run(M, code):
    m = importlib.import_module(M.__name__ + ".physics.vector")
    N = m.ReferenceFrame("N")
    q0, q1, q2, q3 = m.dynamicsymbols("q0 q1 q2 q3")
    u1, u2, u3 = m.dynamicsymbols("u1 u2 u3")
    t = m.dynamicsymbols._t

    def norm(value):
        if value is None:
            return None
        if isinstance(value, (int, str)):
            return type(value).__name__, value
        if isinstance(value, (list, tuple)):
            return type(value).__name__, [norm(x) for x in value]
        if isinstance(value, m.Vector):
            return str(value), [(M.srepr(mat), str(f)) for mat, f in value.args]
        return M.srepr(value), str(value)

    try:
        value = eval(code, vars(m) | locals())
    except (TypeError, ValueError) as error:
        return type(error).__name__, str(error).replace("sympy_bela.", "sympy.")
    return norm(value)


@pytest.mark.parametrize("code", CODES)
def test_motion(code):
    assert run(sympy_bela, code) == run(sympy, code)
