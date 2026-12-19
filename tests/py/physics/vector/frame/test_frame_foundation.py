"""Real frame construction, basis components and coordinate identity."""

import importlib
import inspect
import pickle

import pytest
import sympy
import sympy_bela.sympy as sympy_bela

CASES = [
    "N",
    "N.x",
    "list(N)",
    "N[0]",
    "N[-1]",
    "N['x']",
    "N[3]",
    "N[-4]",
    "N[1.0]",
    "N['bad']",
    "R(1)",
    "R('A',indices=1)",
    "R('A',indices=['a'])",
    "R('A',indices=['a',1,'c'])",
    "R('A',latexs=1)",
    "R('A',latexs=['a'])",
    "R('A',latexs=['a',1,'c'])",
    "R('A',variables=1)",
    "R('A',variables=['a'])",
    "R('A',variables=['a',1,'c'])",
    "R('ABC',indices=('1','2','3'))",
    "R('ABC',latexs=('a','b','c'),variables=('r','s','t'))",
    "C('a',N,0)",
    "C('a',N,3)",
    "C('a',N,1.0)",
    "C('a',N,True)",
    "C(1,N,0)",
    "C('a',None,0)",
    "C('a',N,0)==N[0]",
    "C('a',N,0)==A[0]",
    "hash(C('a',N,0))==hash(N[0])",
    "C('a',N,0).frame is N",
    "C('a',N,0)+N[0]",
    "M.diff(C('a',N,0),N[0])",
    "M.diff(C('a',N,0),A[0])",
    "N[0].subs(N[0],M.Symbol('z'))",
    "C('a',N,0).free_symbols",
    "len({C('a',N,0),N[0],A[0]})",
    "N.dcm(N)",
    "N.dcm(A)",
    "N.dcm(None)",
    "N.x.dot(N.x)",
    "N.x.dot(N.y)",
    "N.x.cross(N.y)",
    "(N.x+N.y).normalize()",
    "N[0]*N.x",
    "(N[0]*N.x).to_matrix(N)",
]


def run(M, code):
    u = importlib.import_module(M.__name__ + ".physics.vector")
    R = u.ReferenceFrame
    C = u.CoordinateSym
    N = R("N")
    A = R("A")

    def norm(v):
        if isinstance(v, R):
            return (
                str(v),
                v.str_vecs,
                v.pretty_vecs,
                v.latex_vecs,
                v.indices,
                tuple(str(x) for x in v.varlist),
            )
        if isinstance(v, u.Vector):
            return str(v), [(str(mat), str(frame)) for mat, frame in v.args]
        if isinstance(v, (tuple, list)):
            return tuple(norm(x) for x in v)
        if isinstance(v, set):
            return sorted(norm(x) for x in v)
        if isinstance(v, dict):
            return sorted((norm(k), norm(x)) for k, x in v.items())
        if isinstance(v, (str, int, bool)):
            return v
        return M.srepr(v), str(v), type(v).__name__, M.latex(v)

    try:
        value = eval(code, {"M": M, "R": R, "C": C, "N": N, "A": A})
    except (ValueError, TypeError, IndexError) as error:
        return type(error).__name__, str(error).replace("sympy_bela.", "sympy.")
    return norm(value)


@pytest.mark.parametrize("code", CASES)
def test_frame_foundation(code):
    assert run(sympy_bela, code) == run(sympy, code)


def test_coordinate_subclass_identity_and_reboxing():
    def check(M):
        u = importlib.import_module(M.__name__ + ".physics.vector")

        class Child(u.CoordinateSym):
            pass

        frame = u.ReferenceFrame("P")
        a = Child("a", frame, 0)
        b = u.CoordinateSym("b", frame, 0)
        expression = a + frame[1]
        recovered = next(v for v in expression.free_symbols if v == a)
        return (
            a == b,
            hash(a) == hash(b),
            len({a, b}),
            recovered.frame is frame,
            M.srepr(a + b),
            str(a + b),
            M.diff(a, b),
        )

    left = check(sympy_bela)
    right = check(sympy)
    assert left[:-1] == right[:-1]
    assert str(left[-1]) == str(right[-1])


def frame_class(root):
    return importlib.import_module(root + ".physics.vector.frame").ReferenceFrame


def display_outcome(fn):
    try:
        return "ok", fn()
    except (TypeError, AttributeError, NotImplementedError, pickle.PickleError) as exc:
        return type(exc).__name__, str(exc).replace("sympy_bela.", "sympy.")


def test_source_alias_and_signature():
    actual, expected = frame_class("sympy_bela"), frame_class("sympy")
    for cls in (actual, expected):
        assert cls.__repr__ is cls.__str__
        assert cls.__repr__.__name__ == "__str__"
    assert str(inspect.signature(actual.__str__)) == str(
        inspect.signature(expected.__str__)
    )


def test_mutated_name_implicit_str_validation():
    def run(root):
        obj = frame_class(root)("N")
        obj.name = 42
        return (
            frame_class(root).__str__(obj),
            display_outcome(lambda: str(obj)),
            display_outcome(lambda: repr(obj)),
        )

    assert run("sympy_bela") == run("sympy")
