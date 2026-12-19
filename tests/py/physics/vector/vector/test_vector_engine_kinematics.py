"""Frame and point kinematics computed by the engine
(`bela_core::physics::vector::{kinematics, point}`): orientations and their
angular velocities, angular accelerations along paths, time and partial
derivatives, `express(..., variables=True)`, point positions, the automatic
velocity search and the one- and two-point theorems, against SymPy, with
the frames' and points' public dictionaries."""

import importlib
import warnings

import pytest
import sympy
import sympy_bela.sympy as sympy_bela
from reference_outcome import expected_outcome

CASES = [
    "A.orient_body_fixed(N,(q1,q2,q3),'123'); A.ang_vel_in(N)",
    "A.orient_space_fixed(N,(q1,q2,q3),'313'); A.ang_vel_in(N)",
    "A.orient_body_fixed(N,(q1,0,q3),'zxy'); A.dcm(N)",
    "A.orient_quaternion(N,(q0,q1,q2,q3)); A.ang_vel_in(N)",
    "A.orient_quaternion(N,(q0,q1,q2,q3)); A.dcm(N)",
    "A.orient_axis(N,N.x+2*N.y,q1); A.ang_vel_in(N)",
    "A.orient_axis(N,N.x+2*N.y,q1); A.dcm(N)",
    "A.orient_axis(N,q1*N.x,q2)",
    "A.orient_axis(N,N.z,q1); B.orient_axis(A,A.x,q2); B.ang_acc_in(N)",
    "A.orient_axis(N,N.z,q1); B.orient_axis(A,A.x,q2); N.ang_vel_in(B)",
    "A.orient_axis(N,N.z,q1); B.orient_axis(A,A.x,q2); B.x.dt(N)",
    "A.orient_axis(N,N.z,q1); B.orient_axis(A,A.x,q2); (q1*B.y+q2*A.x).dt(N)",
    "A.orient_axis(N,N.z,q1); B.orient_axis(A,A.x,q2); time_derivative(q1*B.y,N,2)",
    "A.orient_axis(N,N.z,q1); time_derivative(A[0]*q1,N)",
    "A.orient_axis(N,N.z,q1); time_derivative(A[0]*A.x,N)",
    "A.orient_axis(N,N.z,q1); (q1*A.x+q2*N.y).diff(q1,N)",
    "A.orient_axis(N,N.z,q1); (q1*A.x+q2*N.y).diff(q2,N)",
    "A.orient_axis(N,N.z,q1); (q1*A.x).diff(q1,N,False)",
    "A.orient_axis(N,N.z,q1); express(A[0]*A.x+A[1]*N.y,N,variables=True)",
    "A.orient_axis(N,N.z,q1); express(A[0]*N[1]+A[2],N,variables=True)",
    "A.orient_axis(N,N.z,q1); C.orient_axis(N,N.x,q2); express(A[0]*C[1],N,variables=True)",
    "A.set_ang_vel(N,q1*N.x); A.set_ang_acc(N,0); A.ang_acc_in(N)",
    "A.set_ang_vel(N,q1*N.x); B.set_ang_vel(A,q2*A.y); B.ang_vel_in(N)",
    "A.set_ang_vel(N,q1*N.x); B.ang_vel_in(N)",
    "P=O.locatenew('P',q1*N.x); P.pos_from(O)",
    "P=O.locatenew('P',q1*N.x); Q=P.locatenew('Q',q2*N.y); O.pos_from(Q)",
    "P=Point(2); O.pos_from(P)",
    "P=Point('P'); O.pos_from(P)",
    "O.set_vel(N,0); P=O.locatenew('P',q1*N.x); P.vel(N)",
    "O.set_vel(N,u1*N.y); P=O.locatenew('P',q1*N.x); P.acc(N)",
    "P=O.locatenew('P',q1*N.x); P.vel(N)",
    "O.set_vel(N,0); Q=Point('Q'); Q.set_vel(N,N.x); P=O.locatenew('P',q1*N.x); P.set_pos(Q,N.y); P.vel(N)",
    "O.set_vel(N,0); P=O.locatenew('P',q1*N.x); Q=P.locatenew('Q',N.y); Q.set_pos(O,N.z); Q.vel(N)",
    "A.orient_axis(N,N.z,q1); O.set_vel(N,0); P=O.locatenew('P',l*A.x); P.v2pt_theory(O,N,A)",
    "A.orient_axis(N,N.z,q1); O.set_acc(N,0); P=O.locatenew('P',l*A.x); P.a2pt_theory(O,N,A)",
    "A.orient_axis(N,N.z,q1); O.set_vel(N,0); P=O.locatenew('P',q2*A.x); P.set_vel(A,u2*A.x); P.v1pt_theory(O,N,A)",
    "A.orient_axis(N,N.z,q1); O.set_acc(N,0); P=O.locatenew('P',q2*A.x); P.set_vel(A,u2*A.x); P.set_acc(A,0); P.a1pt_theory(O,N,A)",
    "A.orient_axis(N,N.z,q1); P=O.locatenew('P',l*A.x); P.v2pt_theory(O,N,A)",
    "A.orient_axis(N,N.z,q1); partial_velocity([u1*A.x+u2*N.y, l*u2*A.z],[u1,u2],N)",
    "A.set_ang_vel(N,u1*N.x+u2*A.y); A.partial_velocity(N,u1,u2)",
    "O.set_vel(N,u1*N.x); O.partial_velocity(N,u1)",
    "partial_velocity([u1*u2*N.x],[u1,u2],N)",
]


def run(M, code):
    m = importlib.import_module(M.__name__ + ".physics.vector")
    R = m.ReferenceFrame
    N, A, B, C = R("N"), R("A"), R("B"), R("C")
    O = m.Point("O")
    q0, q1, q2, q3, u1, u2 = m.dynamicsymbols("q0 q1 q2 q3 u1 u2")
    ns = vars(m) | {"M": M, "N": N, "A": A, "B": B, "C": C, "O": O}
    ns |= {"q0": q0, "q1": q1, "q2": q2, "q3": q3, "u1": u1, "u2": u2}
    ns["l"] = M.Symbol("l")
    *setup, last = code.split("; ")

    def norm(v):
        if isinstance(v, m.Vector):
            return [(M.srepr(mat), str(f)) for mat, f in v.args]
        if isinstance(v, (list, tuple)):
            return [str(x) for x in v]
        return M.srepr(v)

    def state():
        out = []
        for f in (N, A, B):
            out.append(sorted((str(k), norm(v)) for k, v in f._ang_vel_dict.items()))
            out.append(sorted((str(k), norm(v)) for k, v in f._ang_acc_dict.items()))
            out.append(sorted((str(k), M.srepr(v)) for k, v in f._dcm_dict.items()))
        for name in ("P", "Q"):
            for p in [O] + ([ns[name]] if name in ns else []):
                for d in (p._pos_dict, p._vel_dict, p._acc_dict):
                    out.append(sorted((str(k), norm(v)) for k, v in d.items()))
        return out

    with warnings.catch_warnings(record=True) as ws:
        warnings.simplefilter("always")
        try:
            for line in setup:
                name, _, rhs = line.partition("=")
                if rhs and name.isidentifier():
                    ns[name] = eval(rhs, ns)
                else:
                    eval(line, ns)
            value = norm(eval(last, ns))
        except (TypeError, ValueError, IndexError, KeyError) as e:
            value = f"{type(e).__name__}: {str(e).replace('sympy_bela.', 'sympy.')}"
        return repr((value, state(), [str(w.message) for w in ws]))


@pytest.mark.parametrize("code", CASES)
def test_engine_kinematics(code, sympy_reference):
    expected = expected_outcome(sympy_reference, code, lambda: run(sympy, code))
    assert run(sympy_bela, code) == expected
