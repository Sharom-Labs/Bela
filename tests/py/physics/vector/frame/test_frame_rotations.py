"""Live source parity for all frame rotation parametrizations."""

import importlib
import warnings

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
CASES = [
    f"A.orient_{kind}_fixed(N,(q1,q2,q3),{order!r})"
    for kind in ("body", "space")
    for order in ORDERS
] + [
    "A.orient_body_fixed(N,(q1,0,M.pi/2),123)",
    'A.orient_space_fixed(N,(q1,0,q3),"zXy")',
    'A.orient_body_fixed(N,(q1,q2,q3),"111")',
    'A.orient_body_fixed(N,(q1,q2),"123")',
    'A.orient_body_fixed(N,(q1,q2,q3),"")',
    "A.orient_quaternion(N,(q0,q1,q2,q3))",
    "A.orient_quaternion(N,(1,0,0,0))",
    "A.orient_quaternion(N,(1,0,0))",
    "A.orient_quaternion(N,(x for x in (q0,q1,q2,q3)))",
    "A.orient_quaternion(N,(N.x,q1,q2,q3))",
    "A.orient_body_fixed(N,(N.x,q1,q2),123)",
    "A.orient_dcm(N,M.eye(3))",
    "A.orient_explicit(N,A._rot(1,q1))",
    "A.orient_dcm(N,A._rot(3,q3))",
    "A.orient_dcm(N,[[1,0,0],[0,1,0],[0,0,1]])",
    "A.orient_dcm(N,M.zeros(2,2))",
    "A.orient_dcm(N,M.zeros(4,4))",
    'A.orient_dcm(N,M.MatrixSymbol("D",3,3))',
    'A.orient(N,"Body",(q1,q2,q3),"xyz")',
    'N.orientnew("C","Quaternion",(q0,q1,q2,q3))',
    'N.orientnew("C","DCM",A._rot(2,q2))',
]


def run(M, code):
    m = importlib.import_module(M.__name__ + ".physics.vector")
    N = m.ReferenceFrame("N")
    A = m.ReferenceFrame("A")
    q0, q1, q2, q3 = m.dynamicsymbols("q0 q1 q2 q3")

    def norm(v):
        if v is None:
            return None
        if isinstance(v, (str, int, bool)):
            return v
        if isinstance(v, dict):
            return sorted((str(k), norm(x)) for k, x in v.items())
        if isinstance(v, m.ReferenceFrame):
            return str(v), norm(v.dcm(N)), norm(v.ang_vel_in(N))
        if isinstance(v, m.Vector):
            return str(v), [(M.srepr(mat), str(f)) for mat, f in v.args]
        if isinstance(v, (list, tuple)):
            return [norm(x) for x in v]
        return M.srepr(v), str(v)

    with warnings.catch_warnings(record=True) as ws:
        warnings.simplefilter("always")
        try:
            value = eval(
                code, {"M": M, "A": A, "N": N, "q0": q0, "q1": q1, "q2": q2, "q3": q3}
            )
        except (TypeError, ValueError, IndexError) as error:
            # SymPy's MatrixBase diagnostic embeds its qualified class name.
            return type(error).__name__, str(error).replace("sympy_bela.", "sympy.")
        result = norm(value)
        if N in A._dcm_dict:
            state = []
            for fn in (A.dcm, A.ang_vel_in, A.ang_acc_in, A.variable_map):
                try:
                    part = fn(N)
                except (ValueError, IndexError) as error:
                    state.append((type(error).__name__, str(error)))
                else:
                    state.append(norm(part))
        else:
            state = None
        return result, state, [(type(w.message).__name__, str(w.message)) for w in ws]


@pytest.mark.parametrize("code", CASES)
def test_rotation(code):
    assert run(sympy_bela, code) == run(sympy, code)
