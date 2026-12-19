"""HolonomicFunction/DifferentialOperator query methods against SymPy:
is_singularics, is_singular and degree, including argument-binding errors."""

import importlib
from types import SimpleNamespace

import pytest
from compat_imports import import_compat


def module(lib):
    return importlib.import_module(f"{lib}.holonomic.holonomic")


METHODS = {
    "is_singularics": lambda lib: module(lib).HolonomicFunction.is_singularics,
    "is_singular": lambda lib: module(lib).DifferentialOperator.is_singular,
    "degree": lambda lib: module(lib).HolonomicFunction.degree,
}


def outcome(fn, *args, **kwargs):
    try:
        return fn(*args, **kwargs)
    except Exception as error:  # noqa: BLE001 -- compare public errors
        return type(error).__name__, str(error)


@pytest.mark.parametrize(
    "method,args,kwargs",
    [
        ("is_singularics", [], {}),
        ("is_singularics", [None, None], {}),
        ("is_singularics", [None], {"extra": 1}),
        ("is_singularics", [SimpleNamespace(y0=[])], {"self": None}),
        ("is_singular", [], {}),
        ("is_singular", [None], {}),
        ("is_singular", [None, 0, 1], {}),
        ("is_singular", [None, 0], {"extra": 1}),
        ("is_singular", [None, 0], {"x0": 1}),
        ("degree", [], {}),
        ("degree", [None, None], {}),
        ("degree", [None], {"extra": 1}),
        ("degree", [None], {"self": None}),
    ],
)
def test_binding_errors(method, args, kwargs):
    assert outcome(METHODS[method]("sympy_bela"), *args, **kwargs) == outcome(
        METHODS[method]("sympy"), *args, **kwargs
    )


@pytest.mark.parametrize("initial", [[], {0: [1]}, {0: [1, 2]}])
def test_is_singularics_initial_condition_shapes(initial):
    def run(lib):
        root = import_compat(lib)
        owner = module(lib)
        x = root.Symbol("x")
        _, dx = owner.DifferentialOperators(root.QQ.old_poly_ring(x), "Dx")
        function = owner.HolonomicFunction(dx - 1, x, 0, initial)
        return function.is_singularics()

    assert run("sympy_bela") is run("sympy")


def _operator(lib, lead):
    root = import_compat(lib)
    owner = module(lib)
    x = root.Symbol("x")
    algebra, _ = owner.DifferentialOperators(root.QQ.old_poly_ring(x), "Dx")
    return root, owner.DifferentialOperator([root.S.One, root.sympify(lead)], algebra)


@pytest.mark.parametrize("leading", ["x", "x**2-1", "x**2+1", "(x-1)**3", "1", "0"])
@pytest.mark.parametrize("point", [0, 1, -1, 0.0, False, None, "0", "1", [], {}])
def test_is_singular_points_are_not_sympified(leading, point):
    def run(lib):
        _, operator = _operator(lib, leading)
        return outcome(operator.is_singular, point)

    assert run("sympy_bela") == run("sympy")


@pytest.mark.parametrize(
    "lead,point", [("x**2+1", "I"), ("2*x-1", "1/2"), ("x**2-2", "sqrt(2)")]
)
def test_is_singular_exact_algebraic_points(lead, point):
    def run(lib):
        root, operator = _operator(lib, lead)
        return operator.is_singular(root.sympify(point))

    assert run("sympy_bela") is run("sympy")


@pytest.mark.parametrize(
    "coefficients",
    [
        ["0"],
        ["1"],
        ["x"],
        ["x**3+1", "1"],
        ["0", "x**2", "x"],
        ["x**3", "0", "x**5"],
        [],
    ],
)
def test_degree_values_and_result_types(coefficients):
    def run(lib):
        root = import_compat(lib)
        owner = module(lib)
        x = root.Symbol("x")
        algebra, _ = owner.DifferentialOperators(root.QQ.old_poly_ring(x), "Dx")
        operator = owner.DifferentialOperator(
            [root.sympify(c) for c in coefficients], algebra
        )
        try:
            value = owner.HolonomicFunction(operator, x).degree()
            return type(value).__name__, str(value)
        except Exception as error:  # noqa: BLE001 -- public differential errors
            return type(error).__name__, str(error)

    assert run("sympy_bela") == run("sympy")
