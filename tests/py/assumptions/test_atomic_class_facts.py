"""#27492: atomic CNF, fixed-theory equivalence, and finite Abs policy.

The upstream unconditional Abs clause is deliberately NOT adopted: Q.nonnegative
is a *finite real* predicate. See docs/notes/assumptions-27492.md.
"""

from itertools import product

import pytest
from sympy_bela.sympy import (
    Abs,
    Add,
    Dummy,
    E,
    Equivalent,
    Implies,
    Q,
    ask,
    nan,
    oo,
    pi,
    symbols,
    zoo,
)
from sympy_bela.sympy.assumptions.cnf import CNF, Literal
from sympy_bela.sympy.assumptions.facts import get_composite_predicates
from sympy_bela.sympy.assumptions.satask import get_relevant_clsfacts, satask
from sympy_bela.sympy.assumptions.sathandlers import class_fact_registry, exactlyonearg

x, y, z = symbols("x y z")


# Complete original pinned body, unchanged (master 33ba4758).
def test_issue_27467():
    s = sum(Dummy() for _ in range(10))
    assert all(len(CNF.to_CNF(f).clauses) < 1000 for f in class_fact_registry(s))


# Complete original pinned body, unchanged. This already passed on native.
def test_issue_29433():
    assert satask(Q.infinite(x + y * pi), Q.zero(y)) is None
    assert satask(Q.rational(x + y * E), Q.zero(y)) is None
    assert satask(Q.integer(x + y * pi), Q.zero(y)) is None
    assert satask(Q.even(x + y * (3**0.5)), Q.zero(y)) is None
    assert satask(Q.odd(x + y * (3**0.5)), Q.zero(y)) is None
    assert satask(Q.positive(x + y * pi), Q.zero(y)) is None


@pytest.mark.parametrize("predicate", list(get_composite_predicates()))
def test_composite_predicate_is_one_atom(predicate):
    assert CNF.from_prop(predicate(x)).clauses == {
        frozenset({Literal(predicate(x), False)})
    }
    # Definitions remain logically available, rather than being dropped to
    # obtain a smaller CNF. The old explicit expansion API remains available.
    definition = get_composite_predicates()[predicate].rcall(x)
    assert satask(Equivalent(predicate(x), definition)) is True


def test_cnf_subclass_retains_1_14_constructor_policy():
    class CustomCNF(CNF):
        pass

    assert type(CustomCNF.to_CNF(Q.real(x))) is CNF


def test_abs_1_14_complete_reviewed_body():
    reviewed = {"sympy_1_14": True, "adopted": None}
    assert satask(Q.nonnegative(abs(x))) is reviewed["adopted"]
    assert satask(Q.positive(abs(x)), ~Q.zero(x)) is reviewed["adopted"]
    assert satask(Q.zero(x), ~Q.zero(abs(x))) is False
    assert satask(Q.zero(x), Q.zero(abs(x))) is True
    assert satask(Q.nonzero(x), ~Q.zero(abs(x))) is None  # x could be complex
    assert satask(Q.zero(abs(x)), Q.zero(x)) is True


def test_complete_guarded_abs_clauses():
    exprs, facts = get_relevant_clsfacts({Abs(x * y)})
    assert exprs == {x * y}
    # EVERY literal, including parity/integer and BOTH zero directions.
    assert facts.clauses == {
        # Sound for every non-NaN argument (|oo| = oo), and what SymPy 1.14's
        # unconditional Q.nonnegative gives Q.extended_real(Abs(x)) by.
        frozenset({Literal(Q.extended_nonnegative(Abs(x * y)))}),
        frozenset({Literal(Q.nonnegative(Abs(x * y))), Literal(Q.finite(x * y), True)}),
        frozenset({Literal(Q.infinite(Abs(x * y))), Literal(Q.infinite(x * y), True)}),
        frozenset({Literal(Q.even(Abs(x * y))), Literal(Q.even(x * y), True)}),
        frozenset({Literal(Q.integer(Abs(x * y))), Literal(Q.integer(x * y), True)}),
        frozenset({Literal(Q.odd(Abs(x * y))), Literal(Q.odd(x * y), True)}),
        frozenset({Literal(Q.zero(Abs(x * y))), Literal(Q.zero(x * y), True)}),
        frozenset({Literal(Q.zero(Abs(x * y)), True), Literal(Q.zero(x * y))}),
    }


@pytest.mark.parametrize("n", [2, 3, 5, 8, 10, 17, 32])
def test_add_class_fact_structure_for_independent_dummies(n):
    args = [Dummy() for _ in range(n)]
    s = Add(*args)
    cnfs = [CNF.to_CNF(f) for f in class_fact_registry(s)]
    # Five all-argument closure rules and two exactly-one antecedents. No
    # variable-name, count-10, or timing threshold special case.
    assert sorted(len(f.clauses) for f in cnfs) == [1, 1, 1, 1, 1, n, n]
    assert sum(len(c) for f in cnfs for c in f.clauses) == 3 * n * n + 7 * n + 5
    for cnf in cnfs:
        for clause in cnf.clauses:
            assert all(lit.lit.arguments[0] in {*args, s} for lit in clause)


@pytest.mark.parametrize("n", [2, 3, 4, 5])
def test_exactly_one_noninteger_clause_truth_table(n):
    args = [Dummy() for _ in range(n)]
    s = Add(*args)
    template = Dummy()
    formula = Implies(exactlyonearg(template, ~Q.integer(template), s), ~Q.integer(s))
    assert formula in class_fact_registry(s)
    cnf = CNF.to_CNF(formula)
    index = {arg: i for i, arg in enumerate(args)}
    index[s] = n
    # Independent propositional evaluation of ALL assignments, including
    # uncertainty in actual arithmetic (not just the all-integer case).
    for bits in product([False, True], repeat=n + 1):
        expected = sum(not bit for bit in bits[:-1]) != 1 or not bits[-1]
        actual = all(
            any(bits[index[lit.lit.arguments[0]]] != lit.is_Not for lit in clause)
            for clause in cnf.clauses
        )
        assert actual == expected


@pytest.mark.parametrize("query", [ask, satask])
@pytest.mark.parametrize("predicate", [Q.nonnegative, Q.real, Q.finite, Q.complex])
def test_abs_finiteness_is_not_invented(query, predicate):
    assert query(predicate(Abs(x))) is None
    assert query(predicate(Abs(x)), Q.finite(x)) is True
    assert query(predicate(Abs(x)), Q.infinite(x)) is False
    assert query(predicate(Abs(x)), Q.zero(x)) is True
    assert query(predicate(Abs(x)), Q.imaginary(x)) is True
    # Untouched, regular counterexample to master's inferred finite norm.
    assert Abs(oo) == oo
    assert query(predicate(Abs(oo))) is False


@pytest.mark.parametrize("query", [ask, satask])
@pytest.mark.parametrize(
    "predicate", [Q.extended_real, Q.extended_nonnegative, Q.extended_positive]
)
def test_abs_extended_facts_hold_for_every_argument(query, predicate):
    # SymPy 1.14 answers True for the first two (its unconditional
    # Q.nonnegative); they hold for an infinite argument too, |oo| = oo.
    expected = None if predicate is Q.extended_positive else True
    assert query(predicate(Abs(x))) is expected
    assert query(predicate(Abs(x)), Q.infinite(x)) is True
    assert query(predicate(Abs(x)), ~Q.zero(x)) is True


@pytest.mark.parametrize("query", [ask, satask])
@pytest.mark.parametrize("value", [oo, -oo, zoo])
def test_held_infinite_norm_is_not_a_finite_real(query, value):
    norm = Abs(value, evaluate=False)
    assert query(Q.nonnegative(norm)) is False
    assert query(Q.real(norm)) is False
    assert query(Q.finite(norm)) is False
    assert query(Q.nonzero(norm)) is False


@pytest.mark.parametrize("query", [ask, satask])
@pytest.mark.parametrize("value", [oo, -oo, zoo])
def test_infinite_numeric_atoms_are_not_finite_complex_or_transcendental(query, value):
    # Explicitly reviewed consequence of supplying intrinsic domain facts:
    # transcendental -> complex -> finite, which excludes these atoms.
    assert query(Q.finite(value)) is False
    assert query(Q.complex(value)) is False
    assert query(Q.transcendental(value)) is False


@pytest.mark.parametrize("query", [ask, satask])
def test_nan_norm_keeps_predicates_unknown_without_a_comparison(query):
    norm = Abs(nan, evaluate=False)
    assert query(Q.nonnegative(norm)) is None
    assert query(Q.real(norm)) is None
    assert query(Q.finite(norm)) is None


@pytest.mark.parametrize("query", [ask, satask])
def test_abs_integer_parity_zero_and_complex_controls(query):
    assert query(Q.integer(Abs(x)), Q.integer(x)) is True
    assert query(Q.even(Abs(x)), Q.even(x)) is True
    assert query(Q.odd(Abs(x)), Q.odd(x)) is True
    assert query(Q.zero(Abs(x)), Q.zero(x)) is True
    assert query(Q.zero(x), Q.zero(Abs(x))) is True
    assert query(Q.even(x), Q.even(Abs(x))) is None
    assert query(Q.odd(x), Q.odd(Abs(x))) is None
    assert query(Q.integer(x), Q.integer(Abs(x))) is None
    # The norm of a finite nonreal nonzero scalar is nonzero-real too:
    # propagating Q.nonzero(arg) instead of ~Q.zero(arg) would be wrong.
    assert query(Q.nonzero(Abs(x)), Q.imaginary(x)) is True
    assert query(Q.nonzero(Abs(x)), Q.finite(x) & ~Q.zero(x)) is True
    assert query(Q.nonzero(Abs(x)), Q.infinite(x)) is False
    assert query(Q.positive(Abs(x)), ~Q.zero(x)) is None
    assert query(Q.positive(Abs(x)), Q.finite(x) & ~Q.zero(x)) is True
    assert query(Q.positive(Abs(x)), Q.infinite(x)) is False


@pytest.mark.parametrize("constant", [pi, E])
@pytest.mark.parametrize(
    "predicate", [Q.infinite, Q.rational, Q.integer, Q.even, Q.odd, Q.positive]
)
def test_zero_multiplier_does_not_constrain_independent_scalar(constant, predicate):
    assert satask(predicate(x + y * constant), Q.zero(y)) is None
    assert ask(Q.zero(y)) is None
    # The independent x still admits a concrete negative, positive, rational,
    # irrational or infinite value; no ambient substitutions are installed.
    assert ask(Q.positive(x)) is None


def test_contradictions_do_not_become_cached_answers():
    contradiction = (
        Q.real(x)
        & (Q.positive(x) | Q.negative(x))
        & Implies(Q.positive(x), Q.zero(x))
        & Implies(Q.negative(x), Q.zero(x))
    )
    for predicate in [Q.real, Q.complex, Q.zero]:
        with pytest.raises(ValueError, match="Inconsistent assumptions"):
            satask(predicate(x), contradiction)
    assert satask(Q.real(x), Q.zero(x)) is True
    assert satask(Q.positive(x)) is None
    with pytest.raises(ValueError, match="Inconsistent assumptions"):
        satask(Q.zero(x), Q.finite(x) & Q.infinite(Abs(x)))
    with pytest.raises(ValueError, match="Inconsistent assumptions"):
        satask(Q.zero(x), Q.infinite(x) & Q.finite(Abs(x)))
