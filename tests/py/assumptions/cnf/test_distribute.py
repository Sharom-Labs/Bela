"""`CNF.rcall` and `distribute_AND_over_OR`: clauses, subclasses and errors."""

import importlib
import inspect

import pytest
from compat_imports import import_compat


@pytest.mark.parametrize("name", ["CNF.rcall", "distribute_AND_over_OR"])
def test_table_binding(name):
    objects = []
    for lib in ["sympy_bela", "sympy"]:
        obj = importlib.import_module(f"{lib}.assumptions.cnf")
        for part in name.split("."):
            obj = getattr(obj, part)
        objects.append(obj)
    assert str(inspect.signature(objects[0])) == str(inspect.signature(objects[1]))


def clauses(cnf):
    return sorted(
        sorted((str(lit.lit), bool(lit.is_Not)) for lit in clause)
        for clause in cnf.clauses
    )


def outcome(f):
    try:
        return ("ok", f())
    except (AttributeError, TypeError, IndexError, ValueError) as exc:
        return (type(exc).__name__, str(exc))


TREES = [
    "x",
    "~x",
    ("AND", "x"),
    ("OR", "x", "y"),
    ("AND", "x", ("OR", "y", "~z")),
    ("OR", ("AND", "x", "~y"), ("AND", "y", "z")),
    ("AND", "True", "False"),
    ("OR", "True", "False"),
    ("OR", "x", "~x"),
    ("AND", ("AND", "x", "y"), "z"),
]


def tree(m, spec):
    if isinstance(spec, tuple):
        return getattr(m, spec[0])(*(tree(m, arg) for arg in spec[1:]))
    lib = import_compat(m.__name__.split(".")[0])
    negated = spec.startswith("~")
    return m.Literal(lib.sympify(spec[1:] if negated else spec), negated)


@pytest.mark.parametrize("spec", TREES)
def test_complete_raw_distribution(spec):
    results = []
    for lib in ["sympy_bela", "sympy"]:
        m = importlib.import_module(f"{lib}.assumptions.cnf")
        expr = tree(m, spec)
        result = m.distribute_AND_over_OR(expr)
        assert type(result) is m.CNF
        assert all(type(c) is frozenset for c in result.clauses)
        results.append(clauses(result))
    assert results[0] == results[1]


@pytest.mark.parametrize(
    "pred", ["Q.positive", "Q.zero", "Q.positive | Q.zero", "Q.positive & ~Q.zero"]
)
@pytest.mark.parametrize("expr", ["x", "x + 1", "0"])
def test_apply_complete_clauses(pred, expr):
    results = []
    for name in ["sympy_bela", "sympy"]:
        lib = import_compat(name)
        m = importlib.import_module(f"{name}.assumptions.cnf")
        namespace = {"Q": lib.Q}
        cnf = m.CNF.to_CNF(eval(pred, namespace))
        before = clauses(cnf)
        result = cnf.rcall(lib.sympify(expr))
        assert type(result) is m.CNF
        assert result is not cnf
        assert clauses(cnf) == before
        results.append(clauses(result))
    assert results[0] == results[1]


@pytest.mark.parametrize("kind", ["AND", "OR"])
def test_subclasses_and_empty_distribution(kind):
    results = []
    for lib in ["sympy_bela", "sympy"]:
        m = importlib.import_module(f"{lib}.assumptions.cnf")
        derived = type("Derived", (getattr(m, kind),), {})
        results.append(
            outcome(
                lambda m=m, derived=derived: clauses(
                    m.distribute_AND_over_OR(derived())
                )
            )
        )
        expr = derived(tree(m, "x"), tree(m, "~y"))
        results.append(
            outcome(lambda m=m, expr=expr: clauses(m.distribute_AND_over_OR(expr)))
        )
    assert results[:2] == results[2:]


@pytest.mark.parametrize("value", [None, 1, "a", [], {}, [1]])
def test_leaf_values_and_errors(value):
    results = []
    for lib in ["sympy_bela", "sympy"]:
        m = importlib.import_module(f"{lib}.assumptions.cnf")
        results.append(
            outcome(
                lambda m=m: (
                    m.distribute_AND_over_OR(value).clauses == {frozenset([value])}
                )
            )
        )
    assert results[0] == results[1]
