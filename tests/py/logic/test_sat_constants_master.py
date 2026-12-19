"""Solver CNFs normalize constants; public Literal CNFs preserve their atoms."""

import itertools

import pytest
import sympy
import sympy_bela.sympy as s
from sympy_bela.sympy.assumptions.cnf import (
    AND,
    CNF,
    OR,
    EncodedCNF,
    Literal,
    distribute_AND_over_OR,
    to_NNF,
)


def test_original_unsatisfiable_ite_and_cnf():
    a, c = s.symbols("a c")
    expr = ~a & ~c & ~s.ITE(c, a, True)
    assert s.satisfiable(expr, algorithm="dpll2") is False
    assert s.satisfiable(s.to_cnf(expr), algorithm="dpll2") is False
    assert list(s.satisfiable(expr, algorithm="dpll2", all_models=True)) == [False]
    # Independent truth table: ~a and ~c force a=c=False, making ITE true.
    assert not any(
        (not av) and (not cv) and not (av if cv else True)
        for av, cv in itertools.product([False, True], repeat=2)
    )
    oa, oc = sympy.symbols("a c")
    old = sympy.satisfiable(~oa & ~oc & ~sympy.ITE(oc, oa, True), algorithm="dpll2")
    assert old[True] is False  # Original 1.14 impossible assignment.


@pytest.mark.parametrize(
    "value,truth", [(True, True), (False, False), (s.true, True), (s.false, False)]
)
def test_public_literal_cnf_and_solver_constant_representations(value, truth):
    normal = to_NNF(value)
    assert isinstance(normal, AND if truth else OR)
    assert normal.args == []
    # Empty NNF folds deliberately retain the public source's IndexError
    # (D1/D2), rather than inventing a return value for distribution.
    with pytest.raises(IndexError, match="tuple index out of range"):
        distribute_AND_over_OR(normal)
    # The public transport matches 1.14, independently of the solver's
    # normalized NNF. In particular False is {0}, not an empty clause.
    assert CNF.to_CNF(value).clauses == {frozenset([Literal(s.sympify(value))])}
    encoded = EncodedCNF()
    encoded.add_prop(value)
    assert encoded.data == ([{1}] if truth else [{0}])
    assert encoded.symbols == ([s.true] if truth else [])
    assert encoded.encoding == ({s.true: 1} if truth else {})


@pytest.mark.parametrize("algorithm", [None, "dpll2", "minisat22", "z3"])
@pytest.mark.parametrize(
    "value,truth", [(True, True), (False, False), (s.true, True), (s.false, False)]
)
def test_public_constant_result_conventions(algorithm, value, truth):
    expected = {True: True} if truth else False
    result = s.satisfiable(value, algorithm=algorithm)
    assert result == expected
    assert type(result) is (dict if truth else bool)
    if truth:
        assert all(type(k) is bool and type(v) is bool for k, v in result.items())
    assert list(s.satisfiable(value, algorithm=algorithm, all_models=True)) == [
        expected
    ]


@pytest.mark.parametrize("algorithm", [None, "dpll2", "minisat22", "z3"])
def test_models_with_nested_constants_against_independent_truth_tables(algorithm):
    a, c = s.symbols("a c")
    cases = [
        (s.ITE(c, a, True), lambda av, cv: av if cv else True),
        (~s.ITE(c, a, True), lambda av, cv: not (av if cv else True)),
        (s.ITE(c, a, False), lambda av, cv: av if cv else False),
        (~s.ITE(c, a, False), lambda av, cv: not (av if cv else False)),
        (s.ITE(c, True, a), lambda av, cv: True if cv else av),
        (s.ITE(c, False, a), lambda av, cv: False if cv else av),
        (s.ITE(c, ~a, True), lambda av, cv: not av if cv else True),
        (
            ~a & ~c & ~s.ITE(c, a, True),
            lambda av, cv: (not av) and (not cv) and not (av if cv else True),
        ),
    ]
    assignments = list(itertools.product([False, True], repeat=2))
    for expr, evaluate in cases:
        expected = {p for p in assignments if evaluate(*p)}
        models = list(s.satisfiable(expr, algorithm=algorithm, all_models=True))
        if not expected:
            assert models == [False]
            continue
        actual = set()
        for model in models:
            assert isinstance(model, dict)
            assert not any(
                k in (s.true, s.false, True, False) and k not in (a, c) for k in model
            )
            for av, cv in assignments:
                env = {a: av, c: cv}
                if all(env[k] == v for k, v in model.items()):
                    actual.add((av, cv))
        assert actual == expected


@pytest.mark.parametrize(
    "value,truth", [(True, True), (False, False), (s.true, True), (s.false, False)]
)
@pytest.mark.parametrize("all_models", [False, True])
def test_trivial_constants_precede_lra_enumeration_dispatch(value, truth, all_models):
    expected = {True: True} if truth else False
    result = s.satisfiable(value, use_lra_theory=True, all_models=all_models)
    assert (list(result) if all_models else result) == (
        [expected] if all_models else expected
    )


def test_nontrivial_lra_enumeration_matches_reference():
    # The typed/lazy backend now supports this unchanged original input.
    # Real 1.14 enumerates it; the former native-only limitation is not an
    # upstream compatibility requirement.
    def run(module):
        x = module.Symbol("x", real=True)
        models = module.satisfiable(x > 0, use_lra_theory=True, all_models=True)
        return [
            [(module.srepr(key), value) for key, value in model.items()]
            for model in models
        ]

    assert run(s) == run(sympy)


def test_legacy_encoded_false_literal_is_not_a_variable():
    encoded = EncodedCNF([{0, 1}], {s.Symbol("a"): 1})
    assert s.satisfiable(encoded) == {s.Symbol("a"): True}
    assert list(s.satisfiable(EncodedCNF([{0}], {}), all_models=True)) == [False]
