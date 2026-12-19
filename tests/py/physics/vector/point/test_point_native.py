"""Point graph, setters and automatic/theorem kinematics vs live SymPy."""

import importlib
import inspect
import pickle
import warnings

import pytest
import sympy
import sympy_bela.sympy as sympy_bela
from compat_imports import import_compat

CODES = [
    "Point(123).name",
    "Point(None).name",
    "str(P)",
    "P.locatenew(4,N.x)",
    'P.locatenew("R",0)',
    'P.locatenew("R",2)',
    "P.set_pos(N,0)",
    "P.set_pos(O,2)",
    "P.set_pos(O,0)",
    "P.pos_from(O)",
    "O.pos_from(P)",
    "P.pos_from(P)",
    'P.pos_from(Point("unconnected"))',
    "P.pos_from(Point(2))",
    "P.pos_from(2)",
    "P.vel(N)",
    "P.acc(N)",
    "P.vel(A)",
    "P.acc(A)",
    "P.set_vel(N,0)",
    "P.set_acc(N,0)",
    "P.set_vel(A,u*A.y)",
    "P.set_acc(N,u*N.x)",
    "P.set_vel(4,2)",
    "P.set_acc(4,N.x)",
    "P.partial_velocity(N,u)",
    "P.partial_velocity(N,u,q)",
    "P.partial_velocity(N)",
    "P.v1pt_theory(O,N,A)",
    "P.v2pt_theory(O,N,A)",
    "P.a1pt_theory(O,N,A)",
    "P.a2pt_theory(O,N,A)",
    "P.v1pt_theory(2,N,A)",
    "P.v2pt_theory(O,2,A)",
    "P.a1pt_theory(O,N,2)",
    "P.a2pt_theory(O,N,2)",
]


def run(M, code):
    m = importlib.import_module(M.__name__ + ".physics.vector")
    N = m.ReferenceFrame("N")
    q, u = m.dynamicsymbols("q u")
    A = N.orientnew("A", "Axis", [q, N.z])
    O = m.Point("O")
    P = O.locatenew("P", q * A.x)
    O.set_vel(N, u * N.x)
    P.set_vel(A, q.diff(m.dynamicsymbols._t) * A.x)

    def norm(value):
        if isinstance(value, (str, int)) or value is None:
            return value
        if isinstance(value, (list, tuple)):
            return type(value).__name__, [norm(v) for v in value]
        if isinstance(value, m.Point):
            return str(value), str(value.pos_from(P))
        if isinstance(value, m.Vector):
            return str(value), [(M.srepr(mat), str(f)) for mat, f in value.args]
        return M.srepr(value), str(value)

    with warnings.catch_warnings(record=True) as ws:
        warnings.simplefilter("always")
        try:
            value = eval(code, vars(m) | locals())
        except (TypeError, ValueError, IndexError, AttributeError) as error:
            return type(error).__name__, str(error).replace("sympy_bela.", "sympy.")
        result = norm(value)
        state = [[(str(k), str(v)) for k, v in d.items()] for d in P._pdlist]
        return result, state, [str(w.message) for w in ws]


@pytest.mark.parametrize("code", CODES)
def test_point(code):
    assert run(sympy_bela, code) == run(sympy, code)


@pytest.mark.parametrize("case", ("missing", "loop", "multiple", "unexpressible"))
def test_velocity_graph_diagnostics(case):
    def run(M):
        m = importlib.import_module(M.__name__ + ".physics.vector")
        N = m.ReferenceFrame("N")
        B = m.ReferenceFrame("B")
        q, u = m.dynamicsymbols("q u")
        P = m.Point("P")
        O = P.locatenew("O", q * N.x)
        if case == "unexpressible":
            O.set_pos(P, q * B.x)
        if case not in ("missing", "loop"):
            O.set_vel(N, u * N.x)
        if case == "loop":
            R = O.locatenew("R", q * N.y)
            P.set_pos(R, -q * N.x - q * N.y)
            S = R.locatenew("S", q * N.z)
            S.set_vel(N, u * N.x)
        if case == "multiple":
            # A unique nearest source, with a farther alternative, fixes the
            # warning's source-point order without depending on object hashes.
            R = P.locatenew("R", q * N.y)
            S = R.locatenew("S", q * N.z)
            S.set_vel(N, 0)
        with warnings.catch_warnings(record=True) as ws:
            warnings.simplefilter("always")
            try:
                value = P.vel(N)
            except ValueError as error:
                result = type(error).__name__, str(error)
            else:
                result = str(value)
            return result, [str(w.message) for w in ws]

    assert run(sympy_bela) == run(sympy)


def point_class(root):
    return importlib.import_module(root + ".physics.vector.point").Point


def display_outcome(fn):
    try:
        return "ok", fn()
    except (TypeError, AttributeError, NotImplementedError, pickle.PickleError) as exc:
        return type(exc).__name__, str(exc).replace("sympy_bela.", "sympy.")


def test_source_alias_and_signature():
    actual, expected = point_class("sympy_bela"), point_class("sympy")
    for cls in (actual, expected):
        assert cls.__repr__ is cls.__str__
        assert cls.__repr__.__name__ == "__str__"
    assert str(inspect.signature(actual.__str__)) == str(
        inspect.signature(expected.__str__)
    )


def test_mutated_name_implicit_str_validation():
    def run(root):
        obj = point_class(root)("N")
        obj.name = 42
        return (
            point_class(root).__str__(obj),
            display_outcome(lambda: str(obj)),
            display_outcome(lambda: repr(obj)),
        )

    assert run("sympy_bela") == run("sympy")


@pytest.mark.parametrize("lib", ["sympy", "sympy_bela"])
def test_mutable_position_graph_and_shortest_paths(lib):
    m = import_compat(lib)
    v = importlib.import_module(f"{lib}.physics.vector")
    n = v.ReferenceFrame("N")
    a, b, c = (v.Point(name) for name in ("same", "same", "C"))
    a.set_pos(b, 2 * n.x)
    b.set_pos(c, m.Symbol("q") * n.y)
    assert a.pos_from(c) == 2 * n.x + m.Symbol("q") * n.y
    assert c.pos_from(a) == -a.pos_from(c)
    assert a.pos_from(a) == v.Vector(0)
    a.set_pos(b, 3 * n.z)
    assert a.pos_from(c) == 3 * n.z + m.Symbol("q") * n.y
    a.set_pos(c, 7 * n.x)
    assert a.pos_from(c) == 7 * n.x
    with pytest.raises(
        ValueError, match="No Connecting Path found between missing and same"
    ):
        a.pos_from(v.Point("missing"))
