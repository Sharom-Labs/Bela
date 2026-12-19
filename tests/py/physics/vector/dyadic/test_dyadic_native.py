"""Dyadic arithmetic, mutation, frame transport and display vs live SymPy."""

import importlib

import pytest
import sympy
import sympy_bela.sympy as sympy_bela

CODES = [
    "D",
    "E",
    "D+E",
    "D-E",
    "-D",
    "2*D",
    "D/2",
    "D/2.0",
    "D*0",
    "D==0",
    "D==E",
    "D==D",
    "D==2",
    "D+0",
    "D.dot(E)",
    "D.dot(N.x)",
    "N.y.dot(D)",
    "D.cross(N.z)",
    "N.y.cross(D)",
    "D.dot(2)",
    "D.cross(2)",
    "(x*N.x+y*A.z).outer(N.x+A.y)",
    "D.to_matrix(N)",
    "D.to_matrix(N,A)",
    "D.express(A)",
    "D.express(A,N)",
    "express(D,N,A,variables=True)",
    "D.dt(N)",
    "D.dt(A)",
    "time_derivative(D,A,2)",
    "D.subs({q:x})",
    "D.xreplace({q:x})",
    "D.applyfunc(lambda v:v**2)",
    "D.applyfunc(1)",
    "D.simplify()",
    "D.doit()",
    "D.evalf(3)",
    "D.evalf(8,subs={q:2,x:3})",
    "Dyadic(0).evalf()",
    "M.latex(D)",
    "M.pretty(D,use_unicode=False)",
    "M.pretty(D,use_unicode=True)",
    "M.pretty((x+y)*(N.x|N.z),use_unicode=False)",
    "M.pretty((x+y)*(N.x|N.z),use_unicode=True)",
    "M.pretty(N.x+N.y,use_unicode=True)",
    "M.pretty((x+y)*N.x,use_unicode=False)",
    "M.pretty((x/y)*N.x,use_unicode=True)",
    "(M.pi*N.x).evalf(2)",
    "N.xx",
    "N.u",
    "D.func(D.args.copy())",
    "Dyadic([])",
]


def run(M, code):
    m = importlib.import_module(M.__name__ + ".physics.vector")
    N = m.ReferenceFrame("N")
    q = m.dynamicsymbols("q")
    A = N.orientnew("A", "Axis", [q, N.z])
    x, y = M.symbols("x y")
    D = (q + x) * (N.x | A.y) - 2 * (A.z | N.x)
    E = (x - y) * (A.y | N.z)

    def norm(v):
        if isinstance(v, (bool, str, int)) or v is None:
            return type(v).__name__, v
        if isinstance(v, m.Vector):
            return str(v), [(M.srepr(mat), str(f)) for mat, f in v.args]
        if isinstance(v, m.Dyadic):
            return str(v), [(norm(c), norm(a), norm(b)) for c, a, b in v.args]
        return type(v).__name__, M.srepr(v), str(v)

    try:
        value = eval(code, vars(m) | locals())
    except (TypeError, ValueError, AttributeError) as error:
        return type(error).__name__, str(error).replace("sympy_bela.", "sympy.")
    return norm(value)


@pytest.mark.parametrize("code", CODES)
def test_dyadic(code):
    assert run(sympy_bela, code) == run(sympy, code)


@pytest.mark.parametrize("case", range(5))
def test_constructor_mutation(case):
    def run(M):
        m = importlib.import_module(M.__name__ + ".physics.vector")
        N = m.ReferenceFrame("N")
        a = M.Symbol("a")
        # The source constructor deliberately groups by printed basis names.
        other = m.ReferenceFrame("N")
        terms = [
            [(a, N.x, N.y), (1, N.x, N.y)],
            [(a, N.x, N.y), (-a, N.x, N.y)],
            [(1, 0, N.x), (2, N.x, 0)],
            [(1, N.x, N.y), (2, other.x, other.y)],
            [(M.S(1), N.x, N.y), (M.S(2), N.y, N.x)],
        ][case]
        d = m.Dyadic(terms)
        return str(d), len(terms), [(str(c), str(a), str(b)) for c, a, b in d.args]

    assert run(sympy_bela) == run(sympy)


@pytest.mark.parametrize(
    "code",
    [
        "find_dynamicsymbols(q+x)",
        "find_dynamicsymbols(q.diff(t)+q)",
        "find_dynamicsymbols(q,exclude=[q])",
        "find_dynamicsymbols(q,exclude=3)",
        "find_dynamicsymbols(q,exclude=0)",
        'find_dynamicsymbols(q,exclude="q")',
        "find_dynamicsymbols(v)",
        "find_dynamicsymbols(v,reference_frame=N)",
        "v.free_dynamicsymbols(N)",
        "(q*N.x+q.diff(t)*N.y).free_dynamicsymbols(N)",
    ],
)
def test_find_dynamicsymbols(code):
    def run(M):
        m = importlib.import_module(M.__name__ + ".physics.mechanics")
        N = m.ReferenceFrame("N")
        q = m.dynamicsymbols("q")
        t = m.dynamicsymbols._t
        x = M.Symbol("x")
        v = q * N.x
        try:
            value = eval(code, vars(m) | locals())
        except (TypeError, ValueError) as error:
            return type(error).__name__, str(error)
        return sorted(M.srepr(x) for x in value)

    assert run(sympy_bela) == run(sympy)
