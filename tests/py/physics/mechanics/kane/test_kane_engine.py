"""KanesMethod's Fr and Fr* and its linearization computed by the engine
(physics::mechanics::kane), compared with live SymPy: a particle and a rigid body with a torque, the
order of the steps' errors (no kinematic equations, Fr* before Fr, a body
list holding something else) and the matrices set on the object."""

import importlib

import pytest
import sympy
import sympy_bela.sympy as sympy_bela
from reference_outcome import expected_outcome

CASES = [
    "km.kanes_equations(bodies, loads)",
    "(km.kanes_equations(bodies, loads), km.mass_matrix, km.forcing)",
    "(km.kanes_equations(bodies, None), km.forcing_full)",
    "km._form_frstar(bodies)",
    "(km._form_fr(loads), km._form_frstar(bodies[::-1]))",
    "km._form_frstar([bodies[0], N])",
    "bare.kanes_equations(bodies, loads)",
    "bare._form_frstar(bodies)",
    "bare._form_fr(None)",
    "km.to_linearizer()",
    "(km.kanes_equations(bodies, loads), km.linearize())",
    "(km.kanes_equations(bodies, dyn_loads), km.linearize())",
    "(km.kanes_equations(bodies, loads), km.linearize(A_and_B=True, op_point=op))",
    "(km.kanes_equations(bodies, dyn_loads), km.linearize(A_and_B=True, op_point=op))",
    "(bare.kanes_equations(bodies, loads), bare.linearize())",
]


def run(M, src):
    me = importlib.import_module(M.__name__ + ".physics.mechanics")
    q1, u1, q2, u2 = me.dynamicsymbols("q1 u1 q2 u2")
    m, l, g, mA, Ixx, Iyy, Izz, T, k = M.symbols("m l g m_A I_xx I_yy I_zz T k")
    N = me.ReferenceFrame("N")
    A = me.ReferenceFrame("A")
    A.orient_axis(N, N.z, q1)
    O = me.Point("O")
    O.set_vel(N, 0)
    P = me.Point("P")
    P.set_pos(O, l * A.x + q2 * A.y)
    P.set_vel(A, q2.diff() * A.y)
    P.v1pt_theory(O, N, A)
    kd = [q1.diff() - u1, q2.diff() - u2]
    km = me.KanesMethod(N, [q1, q2], [u1, u2], kd_eqs=kd)
    bare = me.KanesMethod(N, [q1, q2], [u1, u2])
    bodies = [
        me.Particle("Pa", P, m),
        me.RigidBody("Ab", O, A, mA, (me.inertia(A, Ixx, Iyy, Izz), O)),
    ]
    loads = [(P, -m * g * N.y - k * q2 * A.y), (A, T * N.z)]
    dyn_loads = [(P, -m * g * N.y - k * q2 * A.y), (A, me.dynamicsymbols("T") * N.z)]
    op = {q1: 0, q2: 0, u1: 0, u2: 0}
    try:
        return M.srepr(eval(src, locals()))
    except Exception as e:  # noqa: BLE001 - compare the error
        return f"ERR {type(e).__name__}: {e}".replace("sympy_bela", "sympy")


@pytest.mark.parametrize("src", CASES)
def test_same_as_sympy(src, sympy_reference):
    expected = expected_outcome(sympy_reference, src, lambda: run(sympy, src))
    assert run(sympy_bela, src) == expected
