"""LagrangesMethod's equations and the Linearizer computed by the engine
(physics::mechanics::{lagrange, linearize}), compared with live SymPy: a
pendulum with a load, the nonminimal pendulum with a holonomic constraint
and its linearization, the terms stored on the object, a Linearizer built
directly, and the errors of each step."""

import importlib

import pytest
import sympy
import sympy_bela.sympy as sympy_bela
from reference_outcome import expected_outcome

CASES = [
    "lm.form_lagranges_equations()",
    (
        "(lm.form_lagranges_equations(), lm.mass_matrix, lm.forcing,"
        " lm.mass_matrix_full, lm.forcing_full)"
    ),
    "lm.mass_matrix",
    (
        "(nl.form_lagranges_equations(), nl.lam_vec, nl.lam_coeffs,"
        " nl.mass_matrix_full, nl.forcing_full)"
    ),
    "(nl.form_lagranges_equations(), nl.solve_multipliers(op), nl.rhs())",
    (
        "(nl.form_lagranges_equations(), nl.linearize([q2], [q2d], [q1], [q1d],"
        " op_point=op, A_and_B=True))"
    ),
    "(nl.form_lagranges_equations(), nl.linearize([q2], [q2d], [q1], [q1d], op_point=op))",
    "(nl.form_lagranges_equations(), nl.linearize([q2], [q2d], [], [q1d]))",
    "(nl.form_lagranges_equations(), nl.linearize([q2], [q2d], [q2], [q1d]))",
    (
        "(nl.form_lagranges_equations(), [getattr(nl.to_linearizer([q2], [q2d], [q1], [q1d]), a)"
        " for a in ('f_0', 'f_1', 'f_2', 'f_3', 'f_4', 'f_c', 'f_v', 'f_a', 'q_i', 'q_d', 'r', 'lams')])"
    ),
    "(fr.form_lagranges_equations(), fr.linearize([q1], [q1d], A_and_B=True))",
    "noframe.form_lagranges_equations()",
    "lin.linearize(A_and_B=True)",
    "(lin.linearize(), lin.perm_mat)",
    "linearize.permutation_matrix([q1, q2], [q2, q1])",
    "linearize.permutation_matrix([q1, q2], [q2])",
]


def run(M, src):
    me = importlib.import_module(M.__name__ + ".physics.mechanics")
    linearize = importlib.import_module(M.__name__ + ".physics.mechanics.linearize")
    q1, q2, u1 = me.dynamicsymbols("q1 q2 u1")
    q1d, q2d = me.dynamicsymbols("q1 q2", 1)
    t = me.dynamicsymbols._t
    m, g, l, F, L, k = M.symbols("m g l F L k")
    N = me.ReferenceFrame("N")
    A = me.ReferenceFrame("A")
    A.orient_axis(N, N.z, q1)
    O = me.Point("O")
    O.set_vel(N, 0)
    P = O.locatenew("P", l * A.x)
    P.v2pt_theory(O, N, A)
    lag = m / 2 * l**2 * q1d**2 + m * g * l * M.cos(q1)
    lm = me.LagrangesMethod(lag, [q1], forcelist=[(P, F * A.y)], frame=N)
    Q = me.Point("Q")
    Q.set_pos(O, q1 * N.x + q2 * N.y)
    Q.set_vel(N, q1d * N.x + q2d * N.y)
    lag2 = m / 2 * (q1d**2 + q2d**2)
    nl = me.LagrangesMethod(
        lag2,
        [q1, q2],
        hol_coneqs=[q1**2 + q2**2 - L**2],
        forcelist=[(Q, m * g * N.x)],
        frame=N,
    )
    op = {q1: L, q2: 0, q1d: 0, q2d: 0, q1d.diff(t): 0, q2d.diff(t): 0}
    # A specified force: r holds it.
    fr = me.LagrangesMethod(
        lag, [q1], forcelist=[(P, me.dynamicsymbols("f") * A.y)], frame=N
    )
    noframe = me.LagrangesMethod(lag, [q1], forcelist=[(P, F * A.y)])
    x, v = me.dynamicsymbols("x v")
    lin = linearize.Linearizer(
        M.Matrix([x.diff() - v]),
        M.Matrix([0]),
        M.Matrix([m * v.diff()]),
        M.Matrix([k * x]),
        M.Matrix([0]),
        M.Matrix([]),
        M.Matrix([]),
        M.Matrix([]),
        M.Matrix([x]),
        M.Matrix([v]),
    )
    del u1
    try:
        return M.srepr(eval(src, locals()))
    except Exception as e:  # noqa: BLE001 - compare the error
        return f"ERR {type(e).__name__}: {e}".replace("sympy_bela", "sympy")


@pytest.mark.parametrize("src", CASES)
def test_same_as_sympy(src, sympy_reference):
    expected = expected_outcome(sympy_reference, src, lambda: run(sympy, src))
    assert run(sympy_bela, src) == expected
