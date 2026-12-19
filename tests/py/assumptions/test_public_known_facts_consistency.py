"""Public formula/table consistency with the adopted atomic CNF policy."""

import importlib
import importlib.util
from pathlib import Path

import pytest
import sympy
import sympy_bela.sympy as sympy_bela
from sympy_bela import _sympy_bela
from sympy_bela.sympy.assumptions import ask_generated, facts
from sympy_bela.sympy.assumptions.cnf import CNF, Literal


@pytest.mark.parametrize("part", ["all", "number", "matrix"])
def test_public_generated_clauses_match_public_formula(part):
    formula = {
        "all": facts.get_known_facts,
        "number": facts.get_number_facts,
        "matrix": facts.get_matrix_facts,
    }[part](sympy_bela.Symbol("x"))
    expected = {
        frozenset(Literal(lit.arg.function, lit.is_Not) for lit in clause)
        for clause in CNF.to_CNF(formula).clauses
    }
    getter = getattr(
        ask_generated, f"get_all_known_{part + '_' if part != 'all' else ''}facts"
    )
    assert getter() == expected


OPS = [
    ("get_all_known_facts", "sympy.assumptions.ask_generated.get_all_known_facts"),
    (
        "get_all_known_matrix_facts",
        "sympy.assumptions.ask_generated.get_all_known_matrix_facts",
    ),
    (
        "get_all_known_number_facts",
        "sympy.assumptions.ask_generated.get_all_known_number_facts",
    ),
    ("get_composite_predicates", "sympy.assumptions.facts.get_composite_predicates"),
    ("generate_known_facts_dict", "sympy.assumptions.facts.generate_known_facts_dict"),
    ("single_fact_lookup", "sympy.assumptions.facts.single_fact_lookup"),
    ("lra_satask", "sympy.assumptions.lra_satask.lra_satask"),
    ("get_relevant_clsfacts", "sympy.assumptions.satask.get_relevant_clsfacts"),
    ("Predicate.eval", "sympy.assumptions.assume.Predicate.eval"),
    ("BinaryRelation.eval", "sympy.assumptions.relation.binrel.BinaryRelation.eval"),
    (
        "EqualityPredicate.eval",
        "sympy.assumptions.relation.equality.EqualityPredicate.eval",
    ),
    (
        "GreaterThanPredicate.eval",
        "sympy.assumptions.relation.equality.GreaterThanPredicate.eval",
    ),
    (
        "LessThanPredicate.eval",
        "sympy.assumptions.relation.equality.LessThanPredicate.eval",
    ),
    (
        "StrictGreaterThanPredicate.eval",
        "sympy.assumptions.relation.equality.StrictGreaterThanPredicate.eval",
    ),
    (
        "StrictLessThanPredicate.eval",
        "sympy.assumptions.relation.equality.StrictLessThanPredicate.eval",
    ),
    (
        "UnequalityPredicate.eval",
        "sympy.assumptions.relation.equality.UnequalityPredicate.eval",
    ),
]


def public(lib, path):
    parts = path.split(".")
    for cut in range(len(parts) - 1, 0, -1):
        try:
            obj = importlib.import_module(".".join([lib, *parts[1:cut]]))
        except ImportError:
            continue
        for p in parts[cut:]:
            obj = getattr(obj, p)
        return obj
    raise LookupError(path)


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


@pytest.mark.parametrize(
    "name",
    [
        "get_all_known_facts",
        "get_all_known_matrix_facts",
        "get_all_known_number_facts",
        "get_composite_predicates",
    ],
)
def test_tables_match_reference_and_cache_identity(name, reference_oracle):
    path = next(path for op, path in OPS if op == name)
    ref = public("sympy", path)
    ours = public("sympy_bela", path)
    if name == "get_composite_predicates":
        assert canonical(ours()) == canonical(ref())
    else:
        clauses = reference_oracle.clauses
        reference_tables = reference_oracle.reference_tables

        # The complete old SymPy observation is checked against its read-only
        # pin too; #27492 adopts atomic equivalences, not 1.14 eager expansion.
        assert clauses(ours()) == reference_tables()[name]
    assert ours() is ours()
    if name == "get_composite_predicates":
        assert canonical(_sympy_bela._native_call_as_c(name, (), {})) == canonical(ref())


@pytest.mark.parametrize("generate", [False, True])
def test_fact_lookup_matches_reference_in_both_adapters(generate):
    results = []
    for lib in (sympy, sympy_bela):
        facts = importlib.import_module(f"{lib.__name__}.assumptions.facts")
        x = lib.Symbol("x")
        keys = [lib.Q.even(x), lib.Q.odd(x), lib.Q.zero(x)]
        fact = lib.And(lib.Implies(keys[0], ~keys[1]), lib.Implies(keys[2], keys[0]))
        name = "generate_known_facts_dict" if generate else "single_fact_lookup"
        result = getattr(facts, name)(keys, fact)
        results.append(canonical(result))
        if lib is sympy_bela:
            assert (
                canonical(_sympy_bela._native_call_as_c(name, (keys, fact), {}))
                == results[-1]
            )
    assert results[0] == results[1]
