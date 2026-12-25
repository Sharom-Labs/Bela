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
    ff,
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
    (ff(pi, s["nn"]), "nn"),
    (binomial(s["m"], 3), "m"),
]


@pytest.mark.parametrize("expression, name", FINDINGS, ids=str)
def test_findings(expression, name):
    assert not list(violations(expression, (name,)))


@pytest.mark.parametrize(
    "assumptions, values, signs",
    [
        ({"positive": True}, (S(3),), (True, False, True, False)),
        ({"negative": True}, (S(-3),), (False, True, False, True)),
        ({"zero": True}, (S.Zero,), (False, False, False, False)),
        (
            {"positive": False},
            (S(-3), S.Zero, S.Infinity, I),
            (False, None, None, None),
        ),
        (
            {"negative": False},
            (S(3), S.Zero, S.NegativeInfinity, I),
            (None, False, None, None),
        ),
        ({"extended_positive": True}, (S(3), S.Infinity), (None, False, True, False)),
        (
            {"extended_negative": True},
            (S(-3), S.NegativeInfinity),
            (False, None, False, True),
        ),
        (
            {"infinite": True},
            (S.Infinity, S.NegativeInfinity, S.ComplexInfinity),
            (False, False, None, None),
        ),
        ({"imaginary": True}, (I, -I), (False, False, False, False)),
        ({}, (S(3), S.Zero, S(-3), I, S.NaN), (None, None, None, None)),
    ],
)
def test_finite_real_scaling_preserves_both_sign_answers(assumptions, values, signs):
    x = Symbol("x", **assumptions)
    a = Symbol("a", positive=True)
    predicates = (
        "is_positive",
        "is_negative",
        "is_extended_positive",
        "is_extended_negative",
    )
    for scale, reverse in ((2, False), (-1, True), (2 * a, False), (-2 * a, True)):
        scaled = scale * x
        expected = (signs[1], signs[0], signs[3], signs[2]) if reverse else signs
        for fact, answer in zip(predicates, expected, strict=True):
            assert getattr(scaled, fact) is answer
            for value in values:
                if answer is not None or value is S.NaN:
                    assert getattr(scaled.subs({a: 2, x: value}), fact) is answer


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
