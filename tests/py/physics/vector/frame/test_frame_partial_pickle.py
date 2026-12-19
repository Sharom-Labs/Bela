"""Source parity for partial angular velocities and cyclic frame pickles."""

import copy
import importlib
import pickle

import pytest
import sympy
import sympy_bela.sympy as sympy_bela

CODES = [
    "N.partial_velocity(N)",
    "A.partial_velocity(N,u)",
    "A.partial_velocity(N,u,v)",
    "A.partial_velocity(N,u,v,w)",
    "partial_velocity([u*N.x+v*A.y],(u,v),N)",
    "partial_velocity([u*N.x+v*A.y],(u,v),None)",
    "partial_velocity([u**2*N.x],(u,),N)",
    "partial_velocity([u*N.x],(),N)",
    "partial_velocity(u*N.x,(u,),N)",
    "partial_velocity([u*N.x],u,N)",
    'partial_velocity("hello",(u,),N)',
]


def run(M, code):
    m = importlib.import_module(M.__name__ + ".physics.vector")
    N = m.ReferenceFrame("N")
    A = m.ReferenceFrame("A")
    u, v, w = m.dynamicsymbols("u v w")
    A.set_ang_vel(N, u * A.x + v * N.y)

    def norm(x):
        if isinstance(x, (list, tuple)):
            return type(x).__name__, [norm(v) for v in x]
        return str(x)

    try:
        result = eval(code, vars(m) | locals())
    except (TypeError, ValueError, AttributeError) as error:
        return type(error).__name__, str(error).replace("sympy_bela.", "sympy.")
    return norm(result)


@pytest.mark.parametrize("code", CODES)
def test_partials(code):
    assert run(sympy_bela, code) == run(sympy, code)


def roundtrip(M, protocol):
    m = importlib.import_module(M.__name__ + ".physics.vector")
    N = m.ReferenceFrame("N")
    A = N.orientnew("A", "Axis", [M.Symbol("q"), N.z])
    N[0].extra = "preserved"
    try:
        N1, A1 = pickle.loads(pickle.dumps((N, A), protocol=protocol))
    except (TypeError, NotImplementedError, ValueError) as error:
        return type(error).__name__, str(error)
    return (
        str(N1),
        str(A1),
        N1[0].frame is N1,
        N1[0] != N[0],
        getattr(N1[0], "extra", None),
        str(A1.dcm(N1)),
        str(A1.x.express(N1)),
        N1[0] == N1.varlist[0],
        N1.index == N.index,
        [b.args[0][1] is N1 for b in (N1.x, N1.y, N1.z)],
        [N1[i] is N1.varlist[i] and N1[i].frame is N1 for i in range(3)],
    )


@pytest.mark.parametrize("protocol", range(pickle.HIGHEST_PROTOCOL + 1))
def test_frame_pickle(protocol):
    assert roundtrip(sympy_bela, protocol) == roundtrip(sympy, protocol)


@pytest.mark.parametrize("protocol", range(pickle.HIGHEST_PROTOCOL + 1))
def test_coordinate_pickle(protocol):
    def run(M):
        m = importlib.import_module(M.__name__ + ".physics.vector")
        n = m.ReferenceFrame("N")
        x = n[1]
        x.extra = 17
        try:
            y = pickle.loads(pickle.dumps(x, protocol=protocol))
        except (NotImplementedError, TypeError) as error:
            return type(error).__name__, str(error)
        return str(y), y.frame[1] == y, y != x, getattr(y, "extra", None)

    assert run(sympy_bela) == run(sympy)


def frame_class(root):
    return importlib.import_module(root + ".physics.vector.frame").ReferenceFrame


def display_outcome(fn):
    try:
        return "ok", fn()
    except (TypeError, AttributeError, NotImplementedError, pickle.PickleError) as exc:
        return type(exc).__name__, str(exc).replace("sympy_bela.", "sympy.")


@pytest.mark.parametrize("protocol", range(pickle.HIGHEST_PROTOCOL + 1))
def test_real_frame_copy_and_pickle(protocol):
    def run(root):
        obj = frame_class(root)("N")
        obj.extra = [obj]
        shallow, deep = copy.copy(obj), copy.deepcopy(obj)
        assert shallow.extra is obj.extra
        assert deep.extra is not obj.extra
        assert deep.extra[0] is deep
        before = (str(obj), repr(obj), str(shallow), repr(deep))
        restored = pickle.loads(pickle.dumps(obj, protocol=protocol))
        assert restored.extra[0] is restored
        return before, str(restored), repr(restored)

    expected = display_outcome(lambda: run("sympy"))
    if protocol >= 2:
        assert expected[0] == "ok"
    assert display_outcome(lambda: run("sympy_bela")) == expected
