"""satask helpers against SymPy: SAT checks, relevant facts and bindings."""

import importlib
import importlib.util
import inspect
import itertools
from pathlib import Path

import pytest
import sympy
import sympy_bela.sympy as sympy_bela
from compat_imports import import_compat
from sympy_bela import _sympy_bela


def modules(lib):
    return (
        import_compat(lib),
        importlib.import_module(f"{lib}.assumptions.satask"),
        importlib.import_module(f"{lib}.assumptions.cnf"),
    )


def outcome(function, *args, **kwargs):
    try:
        return ("value", function(*args, **kwargs))
    except Exception as exc:  # noqa: BLE001 -- compare arbitrary public exceptions
        return (type(exc).__name__, str(exc), getattr(exc, "name", None))


def test_public_signature_and_shared_operation():
    _, reference, _ = modules("sympy")
    _, native, _ = modules("sympy_bela")
    assert str(inspect.signature(native.check_satisfiability)) == str(
        inspect.signature(reference.check_satisfiability)
    )


@pytest.mark.parametrize(
    ("prop", "neg", "fact"),
    list(
        itertools.product(
            ["x", "x & y", "x | y", "True", "False"],
            ["~x", "~x | ~y", "True", "False"],
            ["True", "x", "~x", "x & y", "x & ~x", "x | y"],
        )
    ),
)
def test_truth_table_and_input_preservation(prop, neg, fact):
    results = []
    for name in ["sympy", "sympy_bela"]:
        lib, sat, cnf = modules(name)
        props = [cnf.CNF.from_prop(lib.sympify(p)) for p in [prop, neg]]
        base = cnf.EncodedCNF()
        base.add_prop(lib.sympify(fact))
        before_data = [set(clause) for clause in base.data]
        before_encoding = dict(base.encoding)
        before_props = [set(p.clauses) for p in props]
        results.append(outcome(sat.check_satisfiability, *props, base))
        assert base.data == before_data
        assert base.encoding == before_encoding
        assert [p.clauses for p in props] == before_props
    assert results[0] == results[1]


@pytest.mark.parametrize(
    ("args", "kwargs"),
    [
        ([], {}),
        ([None], {}),
        ([None, None], {}),
        ([None, None, None], {}),
        ([None] * 4, {}),
        ([], {"bad": 1}),
        ([None] * 3, {"prop": None}),
        ([None, None, 1], {}),
        ([None, None, []], {}),
        ([None, None, {}], {}),
    ],
)
def test_binding_and_bad_inputs(args, kwargs):
    assert outcome(
        lambda: modules("sympy")[1].check_satisfiability(*args, **kwargs)
    ) == outcome(lambda: modules("sympy_bela")[1].check_satisfiability(*args, **kwargs))


def canonical(value):
    """Compare unordered mathematical contents, not set iteration order."""
    if hasattr(value, "clauses"):
        return ("CNF", canonical(value.clauses))
    if hasattr(value, "lit") and hasattr(value, "is_Not"):
        return ("Literal", str(value.lit), bool(value.is_Not))
    if isinstance(value, dict):
        return tuple(sorted((str(k), canonical(v)) for k, v in value.items()))
    if isinstance(value, (set, frozenset)):
        return tuple(sorted(canonical(v) for v in value))
    if isinstance(value, (list, tuple)):
        return tuple(canonical(v) for v in value)
    return str(value)


@pytest.fixture(scope="module")
def reference_oracle():
    """Load the independent oracle without relying on the pytest launch path."""
    path = (
        Path(__file__).resolve().parents[3]
        / "just/generators/gen_tier1_assumptions_refs.py"
    )
    spec = importlib.util.spec_from_file_location("tier1_assumptions_oracle", path)
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    return module


def test_relevant_class_facts_reference_c_and_no_input_mutation(reference_oracle):
    results = []
    for lib in (sympy, sympy_bela):
        cnf = importlib.import_module(f"{lib.__name__}.assumptions.cnf")
        module = importlib.import_module(f"{lib.__name__}.assumptions.satask")
        x, y = lib.symbols("x y")
        expressions = {x + y}
        relevant = cnf.CNF.from_prop(lib.Q.zero(x))
        before = canonical(relevant)
        result = module.get_relevant_clsfacts(expressions, relevant)
        results.append(canonical(result))
        assert canonical(relevant) == before
        if lib is sympy_bela:
            assert (
                canonical(
                    _sympy_bela._native_call_as_c(
                        "get_relevant_clsfacts", (expressions, relevant), {}
                    )
                )
                == results[-1]
            )
            assert canonical(relevant) == before
            atomic_clauses = reference_oracle.atomic_clauses
            clauses = reference_oracle.clauses

            registry = importlib.import_module(
                "sympy.assumptions.sathandlers"
            ).class_fact_registry
            sx, sy = sympy.symbols("x y")
            expected = set(atomic_clauses(registry(sx + sy)))
            expected.add("Literal(Q.zero(x), False)")
            assert clauses(result[1].clauses) == sorted(expected)
    assert results[0][0] == results[1][0]


def test_relevant_primitive_facts_match_reference_without_representation_changes():
    values = []
    for lib in (sympy, sympy_bela):
        module = importlib.import_module(f"{lib.__name__}.assumptions.satask")
        x = lib.Symbol("x")
        values.append(canonical(module.get_relevant_clsfacts({x})))
    assert values[0] == values[1]
