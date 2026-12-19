"""Source-oracle checks for derivative-safe substitutions and mechanics loads."""

import importlib
import warnings

import pytest
import sympy
import sympy_bela.sympy as sympy_bela
from compat_imports import import_compat
from verified_sympy_bugs import corrected

CODES = [
    "msubs(x,{x:1},smart=1)",
    "msubs(x,{x:1},smart=None)",
    "f._validate_coordinates([a],check_duplicates=None,is_dynamicsymbols=0)",
    "f._sub_func(x,{x:1})",
    "f._sub_func(x.diff(),{x:1})",
    "f._sub_func(x+y,{x:1})",
    "f._tan_repl_func(M.tan(x))",
    "f._fraction_decomp(x/y**2)",
    "f._fraction_decomp(x)",
    "f._smart_subs(M.tan(x)*M.cos(x),{x:M.pi/2})",
    "f._crawl(x+x.diff(),f._sub_func,{x:1})",
    "msubs(x+x.diff(),{x:1})",
    "msubs(x.diff(),{x:1})",
    "msubs(x+x.diff(),{x:1},{x.diff():2})",
    "msubs(x,{x:1},{x:2})",
    "msubs(3,{3:4})",
    "msubs(3,{})",
    "msubs(x,{x:None})",
    "msubs(a,{a:None})",
    "msubs(M.sin(x)/M.cos(x),{x:0},smart=True)",
    "msubs(M.tan(x.diff()),{x:0},smart=True)",
    "msubs(M.tan(x),{x:0})",
    "msubs(x/y,{y:0},smart=True)",
    "msubs(x*(N.x|N.x)+y*(N.y|N.y),{x:0,y:1},smart=True)",
    "msubs(M.Matrix([[x,x.diff()],[y,M.sin(x)]]),{x:1,y:2})",
    "msubs(M.ImmutableMatrix([[x,y]]),{x:1,y:2})",
    "f._validate_coordinates([x,y],[u])",
    "f._validate_coordinates(x,u)",
    "f._validate_coordinates([x,x],[u])",
    "f._validate_coordinates([x],[u,u])",
    "f._validate_coordinates([x],[x])",
    "f._validate_coordinates([x],[u],u_auxiliary=[u])",
    "f._validate_coordinates([x],[u],u_auxiliary=[y,y])",
    "f._validate_coordinates([a,0],[x])",
    "f._validate_coordinates([a,0],[x],is_dynamicsymbols=False)",
    "f._validate_coordinates([x,x],[u],check_duplicates=False)",
    "f._validate_coordinates((v for v in [x,x]),None)",
    "f._parse_linear_solver(M.Matrix.LUsolve) is M.Matrix.LUsolve",
    'f._parse_linear_solver("LU")(M.Matrix([[2,0],[0,3]]),M.Matrix([4,6]))',
    'f._parse_linear_solver("bad")(M.Matrix([[2]]),M.Matrix([4]))',
    'f._parse_linear_solver("LU").__name__',
    "loads.Force(P,N.x)",
    "loads.Force(p,N.y)",
    "loads.Torque(N,N.z)",
    "loads.Torque(b,N.y)",
    "loads.Torque(p,N.x)",
    "loads.Force(N,N.x)",
    "loads.Torque(P,N.x)",
    "loads.Force(P,0)",
    "loads.Torque(N,0)",
    "loads.LoadBase(P,N.x)",
    "loads.Force(P,N.x)+loads.Force(P,N.y)",
    "loads.Torque(N,N.x)*3",
    "loads.gravity(-2*N.z,p,b)",
    "loads.gravity(0,p)",
    "loads.gravity(N.x,0)",
    "loads._parse_load((P,N.x))",
    "loads._parse_load((N,N.y))",
    "loads._parse_load(loads.Force(P,N.x))",
    "loads._parse_load((P,))",
    "loads._parse_load((P,N.x,0))",
    "loads._parse_load((0,N.x))",
    "loads._parse_load([P,N.x])",
    "loads._parse_load(3)",
    "f.inertia(N,1,2,3)",
    "f.inertia_of_point_mass(2,N.x,N)",
    "f.gravity(-2*N.z,p)",
    "f._f_list_parser([],N)",
    "f._f_list_parser([(P,N.y),(N,N.z)],N)",
    "f._f_list_parser([(0,N.x)],N)",
    "f._f_list_parser([(P,)],N)",
    "f._f_list_parser((v for v in []),N)",
]


def run(M, code):
    m = importlib.import_module(M.__name__ + ".physics.mechanics")
    f = importlib.import_module(M.__name__ + ".physics.mechanics.functions")
    loads = importlib.import_module(M.__name__ + ".physics.mechanics.loads")
    N = m.ReferenceFrame("N")
    P = m.Point("P")
    P.set_vel(N, N.x)
    p = m.Particle("p", P, 2)
    b = m.RigidBody("b", P, N, 3)
    x, y, u = m.dynamicsymbols("x y u")
    a = M.Symbol("a")
    msubs = m.msubs

    def norm(v):
        if isinstance(v, (tuple, list)):
            return type(v).__name__, [norm(x) for x in v]
        if isinstance(v, (str, int, bool)) or v is None:
            return type(v).__name__, v
        return M.srepr(v), str(v)

    with warnings.catch_warnings(record=True) as caught:
        warnings.simplefilter("always")
        try:
            result = norm(eval(code, locals()))
        except (
            TypeError,
            ValueError,
            AttributeError,
            IndexError,
            NotImplementedError,
        ) as e:
            result = type(e).__name__, str(e).replace("sympy_bela.", "sympy.")
    return result, [
        (w.category.__name__, str(w.message).replace("sympy_bela.", "sympy."))
        for w in caught
    ]


@pytest.mark.parametrize("code", CODES)
def test_mechanics_utility_oracle(code):
    expected = run(sympy, code)
    if code == "msubs(x/y,{y:0},smart=True)":
        expected = corrected(
            ("mechanics.msubs.integer-denominator", "zero-oracle"), expected
        )
    assert run(sympy_bela, code) == expected


@pytest.mark.parametrize("lib", ["sympy", "sympy_bela"])
def test_msubs_maps_barriers_and_smart(lib):
    root = import_compat(lib)
    f = importlib.import_module(f"{lib}.physics.mechanics.functions")
    x, y = root.symbols("x y")
    fun = root.Function("f")(x)
    derivative = root.Derivative(fun, x)
    assert f.msubs(x + y, {x: y, y: x}) == x + y
    assert f.msubs(x + y, {x: 2}, {x: 4, y: 3}, unused=True) == 7
    assert f.msubs(derivative + fun, {fun: 2}) == derivative + 2
    assert f.msubs(root.sin(x) / root.tan(x), {x: 0}, smart=True) == 1
    assert f.msubs(root.Matrix([[x, y]]), {x: 3}) == root.Matrix([[3, y]])


@pytest.mark.parametrize("name", ["msubs", "_smart_subs"])
def test_verified_integer_denominator_bug(name):
    def outcome(lib):
        root = import_compat(lib)
        functions = importlib.import_module(f"{lib}.physics.mechanics.functions")
        x, y = root.symbols("x y")
        try:
            kwargs = {"smart": True} if name == "msubs" else {}
            return ("ok", str(getattr(functions, name)(x / y, {x: 6, y: 3}, **kwargs)))
        except AttributeError as error:
            return (type(error).__name__, str(error))

    key = ("mechanics.msubs.integer-denominator", name)
    assert outcome("sympy_bela") == corrected(key, outcome("sympy")) == ("ok", "2")
    # Independent algebra, not an expectation inferred from native msubs.
    x, y = sympy.symbols("x y")
    assert (x / y).subs({x: 6, y: 3}, simultaneous=True) == sympy.Rational(6, 3) == 2


@pytest.mark.parametrize("exclude", [None, [], 0, 1, "x"])
def test_find_dynamicsymbols_exclude(exclude):
    out = []
    for root in (sympy, sympy_bela):
        mech = importlib.import_module(root.__name__ + ".physics.mechanics")
        x = mech.dynamicsymbols("x")
        t = mech.dynamicsymbols._t
        expr = x + x.diff(t) + root.Function("f")(t, root.Symbol("u"))
        try:
            found = mech.find_dynamicsymbols(expr, exclude=exclude)
            out.append(("ok", tuple(sorted(map(str, found)))))
        except TypeError as exc:
            out.append(("TypeError", str(exc)))
    assert out[0] == out[1]
