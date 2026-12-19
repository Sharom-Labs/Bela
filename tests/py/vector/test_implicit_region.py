"""``ImplicitRegion``'s regular and singular points, multiplicities and
rational parametrizations against SymPy's."""

import importlib

import pytest
import sympy
import sympy.vector
import sympy_bela.sympy as sympy_bela
import sympy_bela.sympy.vector as _bela_sympy_vector  # noqa: F401 - load the submodule
from module_namespace import public

REGIONS = [
    "(x, y), (x + 2)**2 + (y - 3)**2 - 16",
    "(x, y), x**2 - 4*y",
    "(x, y, z), (x + y + z)**4",
    "(x, y), (y-1)**2 - x**3 + 2*x**2 - x",
    "(x, y, z), x**2 + y**2 - z**4",
    "(x, y, z), z**2 - x**2 - y**2",
    "(x, y, z), x*y*z + y**4 - x**2*z**2",
    "(x, y), Eq(x**2 + y**2, 4)",
    "(x, y, z), x**2 + y**2 + z**2 - 4",
    "(x, y), (x - S(1)/2)**2 + y**2 - (S(1)/4)**2",
    "(x, y), (x - 1/2)**2 + y**2 - (1/4)**2",
    "(x, y), x*y - 1",
    "(x, y), x*y + x + 3",
    "(x, y), 2*x**2 + 3*y**2 - 5",
    "(x, y), 3*x**2 + 2*x*y + 5*y**2 - 7*x + 1",
    "(x, y), x**2 + 2*x*y + y**2 + x - 3",
    "(x, y), x**2 - 2*x*y + 3*y**2 - 2*x - 5*y + 3/2",
    "(x, y), x**2 + y**2 + 1",
    "(x, y), x**3 + y**3 - 3*x*y",
    "(x, y), Eq(y, 3*x + 2)",
    "(x, y, z), x + y + z",
    "(x,), x**2 - 16",
    "(x,), x**2 + 1",
]

CALLS = [
    "regular_point()",
    "singular_points()",
    "rational_parametrization()",
    "rational_parametrization(t)",
    "rational_parametrization(('s', 'r'))",
    "rational_parametrization(parameters=(t, s))",
    "multiplicity((0, 0, 0)[:len(r.variables)])",
]

EXTRA = [
    "parametric_region_list(ImplicitRegion((x, y), x**2 + y**2 - 4))",
    "parametric_region_list(ImplicitRegion((x, y), (x - 3)**2 + y**2 - 9), ('u',))",
    "parametric_region_list(ImplicitRegion((x, y, z), x**2 + y**2 + z**2 - 4))",
    "parametric_region_list(ImplicitRegion((x, y), y - 3*x))",
    "parametric_region_list(ImplicitRegion((x,), x - 3))",
    "vector_integrate(45, ImplicitRegion((x, y), x**2 + y**2 - 4))",
    "vector_integrate(1, ImplicitRegion((x, y), (x - 2)**2 + (y - 1)**2 - 9))",
    (
        "ImplicitRegion((x, y), (x - 1/2)**2 + y**2 - (1/4)**2)"
        ".rational_parametrization(reg_point=(3/4, 0))"
    ),
    (
        "ImplicitRegion((x, y), (x + 2)**2 + (y - 3)**2 - 16)"
        ".rational_parametrization(reg_point=(2, 3))"
    ),
    "ImplicitRegion((x, y), x**2 + y**2 - 4).rational_parametrization(parameters=('u', 'v'))",
    "parametric_region_list(ImplicitRegion((x, y), x**2 + y**2 - 4), parameters=('u', 'v'))",
    "parametric_region_list(Circle(Point(0, 0), 2), parameter='u')",
]


def run(M, src, region=None):
    ns = public(M, "__")
    ns.update({k: getattr(M.vector, k) for k in M.vector.__all__})
    ns.update(zip("xyzst", M.symbols("x y z s t")))
    try:
        if region is not None:
            ns["r"] = eval(f"ImplicitRegion({region})", ns)
        out = eval(src, ns)
    except Exception as e:  # noqa: BLE001
        return f"ERR {type(e).__name__}: {e}"
    return M.srepr(out)


REGION_CASES = [(f"r.{call}", region) for call in CALLS for region in REGIONS]
POINT_CASES = [(src, None) for src in EXTRA]


@pytest.fixture(scope="module")
def implicit_region_references(stored_reference_store, request):
    cases = REGION_CASES + POINT_CASES
    answers = stored_reference_store.expected(
        "SymPy ImplicitRegion point and parametrization calls; srepr or exception",
        {"cases": cases},
        lambda: [run(sympy, src, region) for src, region in cases],
        test=request.node.nodeid,
    )
    return dict(zip(cases, answers, strict=True))


@pytest.mark.parametrize("region", REGIONS)
@pytest.mark.parametrize("call", CALLS)
def test_same_as_sympy(region, call, implicit_region_references):
    src = f"r.{call}"
    assert run(sympy_bela, src, region) == implicit_region_references[src, region]


@pytest.mark.parametrize("src", EXTRA)
def test_reg_point(src, implicit_region_references):
    assert run(sympy_bela, src) == implicit_region_references[src, None]


def test_conic_coeff_complex_coefficient():
    # Table-fuzzer finding: Expr.coeff(x, 0) of an Add inside an Add.
    def run_conic(M):
        conic_coeff = importlib.import_module(
            M.__name__ + ".vector.implicitregion"
        ).conic_coeff
        x, y = M.symbols("x y")
        try:
            return M.srepr(
                conic_coeff(
                    (M.I + x, y), 2 * x**2 + 3 * x * y + 4 * y**2 + 5 * x + 6 * y + 7
                )
            )
        except Exception as error:  # noqa: BLE001 - compare the error
            return type(error).__name__, str(error)

    assert run_conic(sympy_bela) == run_conic(sympy)
