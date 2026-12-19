"""ask answers must hold at every point that satisfies the facts.

Each case pairs a query with facts and a pool of concrete values that
satisfy those facts, edge values (0, 1, -1, oo, zoo) included. A True or
False answer is checked against the value at every point; None is always
allowed. The edge points are where the old closure, parity and
sign rules gave wrong answers: a zero factor absorbs the product
(0*pi = 0), 0*oo and oo - oo are nan, sqrt of a negative real is not real,
1/oo = 0, acot(-1) = -pi/4 and acos(1) = 0.
"""

import itertools

import pytest
from hypothesis import given
from hypothesis import strategies as st
from sympy_bela.sympy import (
    I,
    N,
    Q,
    Rational,
    S,
    Symbol,
    acos,
    acot,
    ask,
    atan,
    cos,
    exp,
    log,
    nan,
    oo,
    pi,
    re,
    sin,
    sqrt,
    zoo,
)

x, y = Symbol("x"), Symbol("y")

INTEGERS = [S(0), S(1), S(-1), S(2), S(-3)]
RATIONALS = [S(0), S(1), Rational(-3, 2), Rational(1, 3)]
IRRATIONALS = [sqrt(2), -sqrt(2), pi, sqrt(2) / 2, 1 + sqrt(3)]
REALS = INTEGERS + [Rational(1, 2), Rational(-1, 2), sqrt(2), -pi]
IMAGINARIES = [I, -I, -2 * I, sqrt(2) * I]
COMPLEXES = [S(0), S(1), I, 1 + I, Rational(-1, 2) + 2 * I]
INFINITIES = [oo, -oo, zoo]

CASES = [
    # F1: sqrt and odd roots of a real need a nonnegative base.
    (Q.real(sqrt(x)), Q.real(x), {x: REALS}),
    (Q.real(x ** Rational(1, 3)), Q.real(x), {x: REALS}),
    (
        Q.real(x ** Rational(-1, 2)),
        Q.real(x) & ~Q.zero(x),
        {x: [S(1), S(-1), S(4), S(-4)]},
    ),
    (
        Q.real(x**y),
        Q.real(x) & Q.positive(y),
        {x: REALS, y: [Rational(1, 2), S(1), S(2)]},
    ),
    (Q.real(x**y), Q.real(x) & Q.integer(y), {x: [S(1), S(-1), S(2)], y: INTEGERS}),
    # F3: closure under products and powers.
    (Q.irrational(pi * x), Q.integer(x), {x: INTEGERS}),
    (Q.rational(pi * x), Q.rational(x), {x: RATIONALS}),
    (
        Q.rational(x * y),
        Q.rational(x) & Q.irrational(y),
        {x: RATIONALS, y: IRRATIONALS},
    ),
    (
        Q.algebraic(x * y),
        Q.algebraic(x) & Q.transcendental(y),
        {x: RATIONALS, y: [pi, -pi]},
    ),
    (Q.complex(1 / x), Q.complex(x), {x: COMPLEXES}),
    (Q.algebraic(1 / x), Q.algebraic(x), {x: RATIONALS}),
    (Q.algebraic(1 / x), Q.zero(x), {x: [S.Zero]}),
    (Q.complex(log(x)), Q.complex(x), {x: COMPLEXES}),
    (Q.complex(log(x)), Q.zero(x), {x: [S.Zero]}),
    (Q.finite(log(x)), Q.extended_positive(x), {x: [S.One, S(2), oo]}),
    (Q.real(re(x)), Q.infinite(x), {x: [oo, -oo]}),
    (Q.complex(exp(x)), Q.positive_infinite(x), {x: [oo]}),
    (
        Q.complex(x**y),
        Q.complex(x) & Q.complex(y),
        {x: COMPLEXES, y: [S(-1), S(0), I, S(2)]},
    ),
    (Q.extended_real(x * y), Q.real(x) & Q.imaginary(y), {x: REALS, y: IMAGINARIES}),
    (Q.extended_real(1 / x), Q.real(x), {x: REALS}),
    (
        Q.extended_real(x + y),
        Q.positive_infinite(x) & Q.negative_infinite(y),
        {x: [oo], y: [-oo]},
    ),
    (Q.extended_real(x * y), Q.positive_infinite(x) & Q.real(y), {x: [oo], y: REALS}),
    (
        Q.extended_real(x**y),
        Q.real(x) & Q.real(y),
        {x: REALS, y: [Rational(1, 2), S(2)]},
    ),
    # F4: 0*oo is nan.
    (Q.zero(x * y), Q.zero(x) & Q.infinite(y), {x: [S(0)], y: INFINITIES}),
    # F11: an integer factor may be 0; sqrt(2)**2 = 2.
    (Q.integer(x * y), Q.integer(x) & Q.irrational(y), {x: INTEGERS, y: IRRATIONALS}),
    (Q.even(x * y), Q.integer(x) & Q.irrational(y), {x: INTEGERS, y: IRRATIONALS}),
    (Q.even(x * y), Q.even(x) & Q.irrational(y), {x: [S(0), S(2)], y: IRRATIONALS}),
    (Q.even(x**2), Q.irrational(x), {x: IRRATIONALS}),
    (Q.even(x**2), Q.imaginary(x), {x: IMAGINARIES}),
    # F12: 0 is not imaginary; imaginaries can cancel.
    (Q.imaginary(x * y), Q.imaginary(x) & Q.real(y), {x: IMAGINARIES, y: REALS}),
    (Q.imaginary(x + y), Q.imaginary(x) & Q.real(y), {x: IMAGINARIES, y: REALS}),
    (
        Q.imaginary(x + y),
        Q.imaginary(x) & Q.imaginary(y),
        {x: IMAGINARIES, y: IMAGINARIES},
    ),
    # F18: an infinite base to a negative power is 0; 2**-oo = 0.
    (Q.finite(1 / x), Q.infinite(x), {x: INFINITIES}),
    (Q.finite(x**y), Q.infinite(x) & Q.negative(y), {x: INFINITIES, y: [S(-1), S(-2)]}),
    (Q.finite(2**y), Q.infinite(y), {y: [oo, -oo]}),
    (Q.finite(x**y), Q.real(x) & Q.imaginary(y), {x: REALS, y: IMAGINARIES}),
    # F9, F10: inverse trig signs at the edges.
    (Q.positive(acot(x)), Q.real(x), {x: REALS}),
    (Q.positive(acot(x)), Q.negative(x), {x: [S(-1), S(-2)]}),
    (
        Q.positive(acos(x)),
        Q.nonnegative(x + 1) & Q.nonpositive(x - 1),
        {x: [S(-1), S(0), S(1), Rational(1, 2)]},
    ),
    (Q.positive(atan(x)), Q.positive_infinite(x), {x: [oo]}),
]


def _exact(v):
    """The evaluated value as an exact or numeric complex, or a marker."""
    if v in (oo, -oo, zoo, nan):
        return v
    return complex(N(v, 30))


def oracle(pred, v):
    """True/False when the value decides the predicate, else None."""
    e = _exact(v)
    finite = e not in (oo, -oo, zoo, nan)
    if pred == Q.finite:
        return finite
    if pred == Q.extended_real:
        if e in (oo, -oo):
            return True
        return finite and abs(e.imag) < 1e-20
    if not finite:
        # Every other predicate here implies finite.
        return False
    re, im = e.real, e.imag
    if pred == Q.real:
        return abs(im) < 1e-20
    if pred == Q.complex:
        return True
    if pred == Q.imaginary:
        return abs(re) < 1e-20 and abs(im) > 1e-20
    if pred == Q.zero:
        return abs(e) < 1e-20
    if pred == Q.positive:
        return abs(im) < 1e-20 and re > 1e-20
    if v.is_Rational:
        return {
            Q.rational: True,
            Q.irrational: False,
            Q.algebraic: True,
            Q.integer: v.is_Integer,
            Q.even: v.is_Integer and v % 2 == 0,
        }.get(pred)
    return None


def _points(case):
    _, _, pools = case
    syms = list(pools)
    for values in itertools.product(*(pools[s] for s in syms)):
        yield dict(zip(syms, values))


@pytest.mark.parametrize("case", CASES, ids=lambda c: str(c[0]) + " | " + str(c[1]))
def test_ask_answer_holds_at_every_sampled_point(case):
    query, facts, _ = case
    answer = ask(query, facts)
    if answer is None:
        return
    pred, expr = query.function, query.arguments[0]
    for point in _points(case):
        truth = oracle(pred, expr.xreplace(point))
        if truth is not None:
            assert truth == answer, (query, facts, point)


@given(
    f=st.sampled_from([exp, cos, sin]),
    pred=st.sampled_from([Q.finite, Q.complex]),
    finite=st.booleans(),
)
def test_entire_functions_match_brute_force_over_finite_and_infinite_inputs(
    f, pred, finite
):
    facts = Q.complex(x) if finite else Q.extended_real(x)
    values = COMPLEXES if finite else [*REALS, oo, -oo]
    # Sine and cosine have no value at real infinity (their oscillatory
    # accumulation set is not a finite complex value).
    expected = {
        False if f in (cos, sin) and value in (oo, -oo) else oracle(pred, f(value))
        for value in values
    }
    result = ask(pred(f(x)), facts)
    if finite:
        assert result is True
    if result is not None:
        assert expected == {result}


def test_plain_symbols_are_not_assumed_finite_or_infinite():
    for f in [exp, cos, sin]:
        assert ask(Q.finite(f(x))) is None
        assert ask(Q.complex(f(x))) is None
    assert ask(Q.complex(log(x))) is None
    assert ask(Q.finite(cos(x)), Q.infinite(x)) is not True
    assert ask(Q.complex(exp(x)), Q.negative_infinite(x)) is True


def test_ask_imaginary_infinity_is_not_imaginary():
    # Q.imaginary implies finite; I*oo is the evaluated form, not a held one.
    assert ask(Q.imaginary(I * oo)) is not True
    assert ask(Q.real(oo + 1)) is not True


def test_ask_hermitian_of_scaled_operator_allows_zero():
    a = Symbol("A", commutative=False)
    assert ask(Q.hermitian(I * a), Q.hermitian(a)) is not False


def test_ask_even_of_huge_exact_power_is_structural():
    from sympy_bela.sympy import Pow

    huge = Pow(3, 10**8, evaluate=False)
    assert ask(Q.even(huge)) is False
    assert ask(Q.even(Pow(6, 10**8, evaluate=False))) is True
    assert ask(Q.integer(huge)) is True
    assert ask(Q.prime(huge)) is False


def test_ask_parity_of_huge_integer_trees_stays_fast():
    from time import perf_counter

    from sympy_bela.sympy import Add, Mul, Pow

    a = Pow(3, 10**8, evaluate=False)
    b = Pow(5, 10**8, evaluate=False)
    even = Pow(6, 10**8, evaluate=False)
    start = perf_counter()
    cases = [
        (a + 1, True),
        (Add(a, even, b, 1, evaluate=False), False),
        (a * b, False),
        (Mul(a, b, even, evaluate=False), True),
    ]
    for expr, expected in cases:
        assert ask(Q.even(expr)) is expected
        assert ask(Q.odd(expr)) is (not expected)
    assert perf_counter() - start < 0.5


def test_extended_real_products_and_sums_exclude_nan():
    # 0*oo and oo + -oo are nan; a lone factor that may be 0 or oo is fine.
    r = Symbol("r", real=True)
    n = Symbol("n", integer=True)
    big = Symbol("big", extended_positive=True, infinite=True)
    small = Symbol("small", extended_negative=True, infinite=True)
    e = Symbol("e", extended_real=True)
    for unknown in [r * oo, n * oo, big + small, r * e]:
        assert unknown.is_extended_real is None
        assert ask(Q.extended_real(unknown)) is None
    for known in [-e, big + 1, 2 * r, big + big]:
        assert known.is_extended_real is True


@pytest.mark.parametrize("f", [exp, cos])
def test_ask_function_of_nonzero_algebraic_non_real_is_transcendental(f):
    # Lindemann-Weierstrass: exp(I) and cos(I) = cosh(1) are transcendental.
    assert ask(Q.algebraic(f(x)), Q.algebraic(x) & Q.imaginary(x)) is False


def test_ask_imaginary_power_and_log_allow_unit_circle():
    # E**(I*pi/2) = I and log((1 + I)/sqrt(2)) = I*pi/4 are imaginary.
    b = Symbol("b")
    assert ask(Q.imaginary(b**x), Q.positive(b) & Q.imaginary(x)) is not False
    unit_circle_ok = Q.complex(x) & ~Q.real(x) & ~Q.imaginary(x)
    assert ask(Q.imaginary(log(x)), unit_circle_ok) is not False
    assert ask(Q.imaginary(exp(x)), Q.real(x)) is False
