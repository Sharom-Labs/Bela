"""Axis orientation, live graph caches, expression and frame derivatives."""

import importlib
import warnings

import pytest
import sympy
import sympy_bela.sympy as sympy_bela

CASES = [
    "B.orient_axis(N,N.x,u)",
    "B.orient_axis(N,N.z,M.pi/3)",
    "A.dcm(N)",
    "N.dcm(A)",
    "B.dcm(N)",
    "N.dcm(B)",
    "A.variable_map(N)",
    "N.variable_map(B)",
    "A.ang_vel_in(N)",
    "N.ang_vel_in(A)",
    "B.ang_vel_in(N)",
    "A.ang_acc_in(N)",
    "A.x.dt(N)",
    "B.y.dt(N)",
    "A.x.diff(q,N)",
    "(q*A.x+u*N.y).diff(u,N,False)",
    "express(A.x,N)",
    "express(A[0]+N[1],N,variables=True)",
    "express(A[0]*A.x,N,variables=True)",
    "time_derivative(q*A.x,N)",
    "time_derivative(q*A.x,N,2)",
    "time_derivative(q*N.x,N,1.0)",
    "time_derivative(q,N,0)",
    "time_derivative(q,N,-1)",
    "time_derivative(q,N,M.Rational(1,2))",
    "A.set_ang_vel(N,0)",
    "A.set_ang_vel(N,u*N.x)",
    "A.set_ang_acc(N,u*N.z)",
    "dot(A.x,N.x)",
    "cross(A.x,N.y)",
    "dot(1,N.x)",
    "cross(1,N.x)",
    "A.orient_axis(N,N.x+N.y,q)",
    "A.orient_axis(N,-N.x,q)",
    "A.orient_axis(N,0,q)",
    "A.orient_axis(N,q*N.x,q)",
    "A.orient_axis(N,q,N.x)",
    "A.orient_axis(N,u,N.y)",
    "A.orient_axis(N,N.x,M.pi/2)",
    'A.orient(N,"Axis",[q,N.y])',
    'N.orientnew("C","Axis",[q,N.z],indices=("1","2","3"))',
    'N.orientnew("C","axis",[q,N.z],rot_order="bad")',
]


def run(M, code):
    m = importlib.import_module(M.__name__ + ".physics.vector")
    R = m.ReferenceFrame
    N = R("N")
    A = R("A")
    B = R("B")
    q, u = m.dynamicsymbols("q u")
    A.orient_axis(N, N.z, q)
    B.orient_axis(A, A.x, u)

    def norm(v):
        if v is None:
            return None
        if isinstance(v, m.Vector):
            return str(v), [(M.srepr(mat), str(f)) for mat, f in v.args]
        if isinstance(v, R):
            return str(v), str(v.dcm(N)), norm(v.ang_vel_in(N))
        if isinstance(v, dict):
            return sorted((str(k), M.srepr(x)) for k, x in v.items())
        return M.srepr(v), str(v)

    with warnings.catch_warnings(record=True) as ws:
        warnings.simplefilter("always")
        try:
            value = eval(
                code, vars(m) | {"M": M, "N": N, "A": A, "B": B, "q": q, "u": u}
            )
        except (TypeError, ValueError, IndexError) as e:
            return type(e).__name__, str(e).replace("sympy_bela.", "sympy.")
        # Reorienting A can deliberately disconnect B's orientation graph.
        # Check that observable state separately from result normalization.
        try:
            b_dcm = str(B.dcm(N))
        except ValueError as error:
            b_dcm = type(error).__name__, str(error)
        return (
            norm(value),
            norm(A.ang_vel_in(N)),
            str(A.dcm(N)),
            b_dcm,
            norm(B.ang_vel_in(N)),
            [(type(w.message).__name__, str(w.message)) for w in ws],
        )


@pytest.mark.parametrize("code", CASES)
def test_frame_kinematics(code):
    assert run(sympy_bela, code) == run(sympy, code)
