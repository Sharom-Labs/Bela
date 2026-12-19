"""Shared ODE classification, problem state and numbered constants."""

import importlib
from itertools import islice

import pytest
import sympy
import sympy_bela.sympy as sympy_bela


def public(lib, path):
    parts = path.split(".")
    for cut in range(len(parts) - 1, 0, -1):
        module = ".".join([lib, *parts[1:cut]])
        try:
            obj = importlib.import_module(module)
        except ModuleNotFoundError as exc:
            if exc.name is None or not (
                module == exc.name or module.startswith(exc.name + ".")
            ):
                raise
            continue
        for part in parts[cut:]:
            obj = getattr(obj, part)
        return obj
    raise LookupError(path)


def problem(M, eq=None, **kwargs):
    cls = public(M.__name__, "sympy.solvers.ode.single.SingleODEProblem")
    x = M.Symbol("x")
    f = M.Function("f")(x)
    if eq is None:
        eq = f.diff(x) + x * f
    return cls(eq, f, x, **kwargs)


def outcome(M, compute):
    try:
        value = compute(M)
    except TypeError as exc:
        return "error", type(exc).__name__, str(exc)
    return "value", value


@pytest.mark.parametrize(
    "field",
    ["order", "eq_preprocessed", "eq_expanded", "eq_high_order_free", "is_autonomous"],
)
def test_properties_are_read_only(field):
    for M in (sympy, sympy_bela):
        p = problem(M)
        with pytest.raises(AttributeError):
            setattr(p, field, 7)
        with pytest.raises(AttributeError):
            delattr(p, field)


def test_preprocessing_override_is_live_and_cached():
    def state(M):
        base = public(M.__name__, "sympy.solvers.ode.single.SingleODEProblem")
        calls = []

        class Problem(base):
            def _get_eq_preprocessed(self):
                calls.append("preprocess")
                return self.sym

        x = M.Symbol("x")
        p = Problem(M.Function("f")(x).diff(x), M.Function("f")(x), x)
        assert p.eq_preprocessed is p.eq_preprocessed
        return M.srepr(p.eq_preprocessed), calls

    assert state(sympy_bela) == state(sympy)


@pytest.mark.parametrize(
    ("num", "start", "prefix"),
    [
        (4, 1, "C"),
        (0, 1, "C"),
        (-3, 1, "C"),
        (2, -2, "D"),
        (3, True, "C"),
        (3, 1.5, "Q"),
    ],
)
def test_numbered_constants(num, start, prefix):
    def state(M):
        p = problem(M)
        p.eq += M.Symbol("C1") + M.Function("C2")(p.sym)
        values = p.get_numbered_constants(num, start, prefix)
        streamed = list(islice(p.iter_numbered_constants(start, prefix), max(0, num)))
        assert values == streamed
        return [M.srepr(v) for v in values]

    assert state(sympy_bela) == state(sympy)


def test_constants_iterator_snapshots_exclusions():
    def state(M):
        p = problem(M)
        p.eq += M.Symbol("C1")
        iterator = p.iter_numbered_constants()
        p.eq += M.Symbol("C2")
        return [str(v) for v in islice(iterator, 3)]

    assert state(sympy_bela) == state(sympy)


@pytest.mark.parametrize("num", ["2", 1.5, None])
def test_numbered_constants_bad_count(num):
    def run(M):
        return problem(M).get_numbered_constants(num)

    assert outcome(sympy_bela, run) == outcome(sympy, run)


@pytest.mark.parametrize("order", [-2, -1, 0, 1, 2, 3])
def test_linear_coefficients(order):
    def state(M):
        p = problem(M)
        x, f = p.sym, p.func
        equations = [
            x + 1,
            f.diff(x) + 2 * f + x,
            f.diff(x, 3) + x * f.diff(x, 2) - M.sin(x),
            f.diff(x) + M.sin(f),
        ]
        values = [p.get_linear_coefficients(eq, f, order) for eq in equations]
        return [
            None if value is None else [(k, M.srepr(v)) for k, v in value.items()]
            for value in values
        ]

    assert state(sympy_bela) == state(sympy)


@pytest.mark.parametrize("bad", ["eq", "func", "sym", "prep"])
def test_constructor_assertions(bad):
    for M in (sympy, sympy_bela):
        cls = public(M.__name__, "sympy.solvers.ode.single.SingleODEProblem")
        x = M.Symbol("x")
        f = M.Function("f")(x)
        args = {"eq": f.diff(x), "func": f, "sym": x, "prep": True}
        args[bad] = 1
        with pytest.raises(AssertionError):
            cls(**args)


@pytest.mark.parametrize("dictionary", [False, True])
@pytest.mark.parametrize(
    "expression",
    ["Derivative(f(x),x)", "Derivative(f(x),x)+f(x)"],
)
def test_classification_matches_sympy(dictionary, expression):
    def state(M):
        x = M.Symbol("x")
        f = M.Function("f")
        eq = M.sympify(expression, locals={"x": x, "f": f})
        value = M.classify_ode(eq, f(x), dict=dictionary)
        if not dictionary:
            return value
        hints = {
            name: type(solver).__name__
            for name, solver in value.items()
            if hasattr(solver, "ode_problem")
        }
        problems = [
            solver.ode_problem
            for solver in value.values()
            if hasattr(solver, "ode_problem")
        ]
        return (
            value["order"],
            value["default"],
            hints,
            M.srepr(problems[0].eq),
            M.srepr(problems[0].func),
        )

    assert state(sympy_bela) == state(sympy)


def test_classification_preserves_factorable_progress_adoption():
    """Master #27686 rejects recursive factorable matches without progress."""

    def classify(M):
        x = M.Symbol("x")
        f = M.Function("f")(x)
        return M.classify_ode(f.diff(x) + x * f - x, f)

    reference = classify(sympy)
    assert reference[0] == "factorable"
    assert classify(sympy_bela) == tuple(h for h in reference if h != "factorable")


def test_classifier_solvers_remain_usable():
    for M in (sympy, sympy_bela):
        x = M.Symbol("x")
        f = M.Function("f")(x)
        result = M.classify_ode(f.diff(x) - f, f, dict=True, hint="1st_linear")
        solver = result["1st_linear"]
        assert solver.matches()
        for solution in solver.get_general_solution():
            assert M.checkodesol(f.diff(x) - f, solution)[0]
