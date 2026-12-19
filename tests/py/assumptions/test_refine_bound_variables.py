"""refine must not apply facts about a free symbol to a bound variable.

A binder's variable (Integral, Sum, Lambda, Subs, Limit, ConditionSet,
ImageSet) is a different variable that shares the free symbol's name, so
``Q.positive(x)`` says nothing about it. Each case compares the value after
refinement with the value before it.
"""

import pytest
from sympy_bela.sympy import (
    Abs,
    ConditionSet,
    ImageSet,
    Integral,
    Lambda,
    Limit,
    Piecewise,
    Q,
    S,
    Subs,
    Sum,
    Symbol,
    refine,
)

x = Symbol("x")


@pytest.mark.parametrize(
    ("expr", "value"),
    [
        (Integral(Abs(x), (x, -1, 1)), 1),
        (Sum(Abs(x), (x, -3, 3)), 12),
        (Subs(Abs(x), x, -1), 1),
        (Limit(Abs(x) / x, x, 0, "-"), -1),
    ],
)
def test_refine_keeps_value_of_binder_over_same_named_variable(expr, value):
    assert refine(expr, Q.positive(x)).doit() == value


def test_refine_keeps_lambda_over_same_named_variable():
    assert refine(Lambda(x, Abs(x)), Q.positive(x))(-2) == 2


def test_refine_keeps_set_builder_over_same_named_variable():
    cs = ConditionSet(x, Abs(x) > 1, S.Reals)
    assert refine(cs, Q.positive(x)) == cs
    assert refine(ImageSet(Lambda(x, Abs(x)), S.Integers), Q.positive(x)) != S.Integers


def test_refine_still_uses_facts_in_free_limits():
    # The upper limit is the free x; only the integrand's x is bound.
    got = refine(Integral(Abs(x), (x, 0, Abs(x))), Q.positive(x))
    assert got == Integral(Abs(x), (x, 0, x))


def test_refine_keeps_declared_facts_of_bound_symbol():
    p = Symbol("p", positive=True)
    got = refine(Lambda(p, Piecewise((1, Q.positive(p)), (0, True))))
    assert got == Lambda(p, 1)


def test_refine_keeps_an_antiderivative_taken_between_limits():
    # The inner, indefinite integral is evaluated at the outer variable.
    e = Integral(Abs(x), x, (x, -1, 1))
    assert refine(e, Q.positive(x)) == e
    assert refine(Integral(Abs(x), x), Q.positive(x)) == Integral(x, x)
