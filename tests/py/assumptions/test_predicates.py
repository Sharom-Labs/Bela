"""Predicate application/evaluation and recursive kind transport share kernels."""

import importlib.util

import pytest
import sympy
import sympy_bela.sympy as s
import sympy_bela.sympy as sympy_bela
from sympy_bela import _sympy_bela


def test_binary_arity_message():
    with pytest.raises(
        ValueError, match=r"^Binary relation takes two arguments, but got 1\.$"
    ):
        s.Q.eq(s.S.One)


@pytest.mark.parametrize(
    "name, lhs, rhs, expected",
    [
        ("ge", s.Integer(2), s.Integer(2), s.S.true),
        ("le", s.Integer(3), s.Integer(2), s.S.false),
        ("le", s.Integer(-(2**64) - 1), s.Integer(-2), s.S.true),
        ("ge", s.sqrt(2), s.Integer(2), s.S.false),
        ("ge", s.oo, s.Integer(2), True),
        ("ge", s.Symbol("p", positive=True), s.S.Zero, True),
        ("ge", s.Symbol("x"), s.S.Zero, None),
        ("gt", s.Integer(3), s.Integer(2), True),
    ],
)
def test_order_predicate_eval_keeps_the_reference_truth_carrier(
    name, lhs, rhs, expected
):
    assert getattr(s.Q, name).eval((lhs, rhs)) is expected


def test_ask_projects_numeric_predicate_truth_to_a_python_bool():
    assert s.ask(s.Q.le(s.Integer(3), s.Integer(2))) is False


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


@pytest.mark.parametrize(
    "name, predicate, args",
    [
        ("Predicate.eval", "integer", (2,)),
        ("BinaryRelation.eval", "eq", (2, 2)),
        ("EqualityPredicate.eval", "eq", (2, 3)),
        ("GreaterThanPredicate.eval", "ge", (3, 2)),
        ("LessThanPredicate.eval", "le", (3, 2)),
        ("StrictGreaterThanPredicate.eval", "gt", (3, 2)),
        ("StrictLessThanPredicate.eval", "lt", (2, 3)),
        ("UnequalityPredicate.eval", "ne", (2, 3)),
    ],
)
def test_predicate_eval_reference_and_c(name, predicate, args):
    path = next(path for op, path in OPS if op == name)
    expected = public("sympy", path)(
        getattr(sympy.Q, predicate), tuple(map(sympy.Integer, args))
    )
    actual = public("sympy_bela", path)(
        getattr(sympy_bela.Q, predicate), tuple(map(sympy_bela.Integer, args))
    )
    assert canonical(actual) == canonical(expected)
    assert (
        _sympy_bela._native_call_as_c(name, (getattr(sympy_bela.Q, predicate), args), {})
        is actual
    )
