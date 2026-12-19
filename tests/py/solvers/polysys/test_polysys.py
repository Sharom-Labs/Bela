"""solve_poly_system, solve_generic, solve_triangulated, the factor_system
family and decompogen/compogen, compared with SymPy."""

import pytest
import sympy
import sympy_bela.sympy as sympy_bela


def namespace(m):
    import importlib

    ns = {
        k: getattr(m, k)
        for k in ("sqrt", "sin", "cos", "exp", "Abs", "Max", "Poly", "I")
    }
    ps = importlib.import_module(m.__name__ + ".solvers.polysys")
    dg = importlib.import_module(m.__name__ + ".solvers.decompogen")
    for k in (
        "solve_poly_system",
        "solve_triangulated",
        "factor_system",
        "factor_system_cond",
        "factor_system_bool",
        "factor_system_poly",
        "_factor_sets",
    ):
        ns[k] = getattr(ps, k)
    ns["decompogen"] = dg.decompogen
    ns["compogen"] = dg.compogen
    ns.update(zip("abcxyz", m.symbols("a b c x y z"), strict=True))
    return ns


def run(m, case):
    try:
        v = eval(case, namespace(m))
    except Exception as e:  # noqa: BLE001
        return f"ERR {type(e).__name__}"
    return structure(m, v)


def structure(m, v):
    if v is None:
        return None
    if isinstance(v, (list, tuple, set, frozenset)):
        items = [structure(m, x) for x in v]
        if isinstance(v, (set, frozenset)):
            items = sorted(map(repr, items))
        return (type(v).__name__, items)
    if isinstance(v, int):
        return v
    if getattr(v, "is_Poly", False):
        return (
            "Poly",
            m.srepr(v.as_expr()),
            str(v.domain),
            [m.srepr(g) for g in v.gens],
        )
    return m.srepr(v)


CASES = [
    "solve_poly_system([x**2 + y + z - 1, x + y**2 + z - 1, x + y + z**2 - 1], x, y, z)",
    # Degree-order/FGLM solver route: preserve roots, their order and form.
    "solve_poly_system([x**2 - y, y**2 - z, z**2 - 1], x, y, z)",
    "solve_poly_system([x/2 + y/3 - 1, y - z, z**2 - 1], x, y, z)",
    "solve_poly_system([x**2 - 1, y - x, z - y, a - z], x, y, z, a)",
    "solve_poly_system([x*y - 1, x*z - 1], x, y, z)",
    "solve_poly_system([x, x - 1, y + z], x, y, z)",
    "solve_poly_system([x**5 - x + 1, y - x, z - y], x, y, z, strict=True)",
    "solve_poly_system([x**2 - a, y - x, z - y], x, y, z)",
    "solve_poly_system([(x - 1)**2 + (y - 1)**2 - a**2, (x - 2)**2 + (y - 2)**2 - a**2], x, y)",
    "solve_poly_system([x**3 - y**3], x, y)",
    "solve_poly_system([x**5 - x + 1], [x], strict=True)",
    "solve_poly_system([(x - 1)*(x**5 - x + 1), y**2 - 1], [x, y])",
    "solve_triangulated([x**2 + y + z - 1, x + y**2 + z - 1, x + y + z**2 - 1], x, y, z)",
    "factor_system([]), factor_system([0]), factor_system([1]), factor_system([1, 0, x])",
    "factor_system_poly([Poly(x**2*y - y, x, y, z), Poly(x**2*z - z, x, y, z)])",
    "_factor_sets([[1, 2], [3, 4], [1, 3, 5], [2, 6]])",
    "decompogen(Max(sqrt(2*x + 3), (2*x + 3)**2), x)",
    "decompogen(x < 5, x)",
]


@pytest.mark.parametrize("case", CASES)
def test_matches_sympy(case):
    assert run(sympy_bela, case) == run(sympy, case)


def polysys(lib):
    import importlib

    return importlib.import_module(lib.__name__ + ".solvers.polysys")


@pytest.mark.parametrize("lib", [sympy, sympy_bela])
def test_solve_generic_tuple_solutions(lib):
    x, y = lib.symbols("x y")
    system = [lib.Poly(x + y - 3, x, y), lib.Poly(x - y - 1, x, y)]
    options = lib.Poly(x + y, x, y)
    result = polysys(lib).solve_generic(system, options)
    assert result == [(2, 1)]
    assert isinstance(result, list) and isinstance(result[0], tuple)
    assert all(isinstance(v, lib.Integer) for v in result[0])
    assert options.gens == (x, y)
    assert system[0].as_expr() == x + y - 3


@pytest.mark.parametrize(
    "first,second",
    [
        ("x**2+y**2-1", "x-y"),
        ("x**2-1", "y**2-4"),
        ("x*y-1", "x+y-3"),
        ("x+y", "x+y-1"),
    ],
)
def test_biquadratic_results_and_unchanged_polys(first, second):
    import importlib

    def inputs(lib):
        f = lib.Poly(lib.sympify(first), lib.Symbol("x"), lib.Symbol("y"))
        g = lib.Poly(lib.sympify(second), lib.Symbol("x"), lib.Symbol("y"))
        options = importlib.import_module(f"{lib.__name__}.polys.polyoptions").Options(
            (lib.Symbol("x"), lib.Symbol("y")), {}
        )
        return f, g, options

    expected_args = inputs(sympy)
    args = inputs(sympy_bela)
    before = str(args[:2])
    expected = polysys(sympy).solve_biquadratic(*expected_args)
    actual = polysys(sympy_bela).solve_biquadratic(*args)
    assert str(actual) == str(expected)
    assert str(args[:2]) == before
