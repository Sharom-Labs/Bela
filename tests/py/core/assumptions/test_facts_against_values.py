"""Property: a True or False fact holds for every value of the symbols."""

import itertools

import pytest
from support.facts_against_values import SYMBOLS, expressions, violations
from sympy_bela.sympy import (
    Abs,
    Eq,
    FiniteSet,
    I,
    Interval,
    Max,
    Min,
    Mod,
    Range,
    Rational,
    S,
    Symbol,
    binomial,
    cosh,
    csch,
    exp,
    floor,
    log,
    pi,
    re,
    rf,
    sech,
    sign,
    sqrt,
    tanh,
)

PARTS = 40
s = SYMBOLS


@pytest.mark.parametrize(
    "part",
    [
        0,
        *(pytest.param(k, marks=pytest.mark.slow) for k in range(1, PARTS)),
    ],
)
def test_no_value_contradicts_a_fact(part):
    wrong = []
    for expression, names in itertools.islice(expressions(), part, None, PARTS):
        wrong += [
            (expression, *found)
            for found in itertools.islice(violations(expression, names), 1)
        ]
    assert not wrong


FINDINGS = [
    (s["ev"] / 3, "ev"),
    (Rational(3, 2) ** s["p"], "p"),
    (sqrt(exp(I * s["nzr"])), "nzr"),
    (2 ** (I * s["p"]), "p"),
    ((-exp(pi)) ** (I * s["pm"]), "pm"),
    (I ** s["w"], "w"),
    (s["ir"] ** 2, "ir"),
    (s["en"] ** -2, "en"),
    (exp(s["er"]), "er"),
    (I * s["r"] ** Rational(1, 3), "r"),
    (cosh(s["r"] + I), "r"),
    (floor(s["w"]), "w"),
    (Mod(s["x"], 3), "x"),
    (Abs(s["tr"]), "tr"),
    (re(s["tr"]), "tr"),
    (Max(s["er"], 2), "er"),
    ((-1) ** (s["m"] / 2), "m"),
    ((-3) ** (3 * s["m"] / 2), "m"),
    (sign(s["i"]) ** 2, "i"),
    (2 * s["inf"], "inf"),
    (sech(s["inf"]), "inf"),
    (sech(s["i"]), "i"),
    (csch(s["r"]), "r"),
    (exp(s["inf"] + I), "inf"),
    (tanh(s["inf"]), "inf"),
    (rf(S.Half, s["m"]), "m"),
    (binomial(s["m"], 3), "m"),
]


@pytest.mark.parametrize("expression, name", FINDINGS, ids=str)
def test_findings(expression, name):
    assert not list(violations(expression, (name,)))


def test_equations_stay_open_where_a_value_solves_them():
    for expression, value in [
        (s["ev"] / 3, 2),
        (Rational(3, 2) ** s["p"], 2),
        (sqrt(exp(I * s["nzr"])), 1),
        (I * s["r"] ** Rational(1, 3), 0),
        (s["ir"] ** 2, 2),
    ]:
        assert Eq(expression, value) not in (S.true, S.false)
    assert S.Integers.contains(s["ev"] / 3) not in (S.true, S.false)
    assert not FiniteSet(s["ev"] / 3).intersect(S.Integers).is_empty
    root = (-1) ** Rational(1, 4)
    assert (root - root**3).is_irrational is not False
    assert ((2 * I) ** (2 * I * pi / log(2))).is_positive is not False


def test_extrema_with_an_undefined_argument():
    # 1/r has no value at r = 0, so Min(0, 1/r) needs none either.
    r = s["r"]
    assert Min(0, 1 / r).is_extended_real is None
    assert Max(s["er"], 2).is_extended_positive is True
    assert Max(s["p"], Symbol("x")).is_positive is True


def test_sets_that_may_be_empty():
    r, t, p, m = s["r"], s["nn"], s["p"], s["m"]
    assert Interval(0, r).is_subset(Interval(1, 5)) is None
    assert Range(0, m).is_subset(Range(1, 5)) is None
    assert Eq(Interval(r, t), FiniteSet(1)) not in (S.true, S.false)
    assert Eq(Interval(1, r), Interval(2, r)) not in (S.true, S.false)
    # With elements the answer is certain.
    assert Interval(0, p).is_subset(Interval(1, 5)) is False
    assert Interval(0, 3).is_subset(Interval(1, 5)) is False
    assert Eq(Interval(1, 1 + p), Interval(2, 2 + p)) == S.false
    assert Eq(Interval(0, p), FiniteSet(1)) == S.false
    assert Range(0, 3).is_subset(Range(1, 5)) is False
