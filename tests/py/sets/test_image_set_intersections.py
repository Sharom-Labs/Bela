"""Parts of image sets, compared with lists of their elements."""

import pytest
from sympy_bela import sympy as sp
from sympy_bela.sympy import (
    FiniteSet,
    I,
    ImageSet,
    Intersection,
    Interval,
    Lambda,
    Range,
    S,
    Symbol,
    log,
    oo,
    pi,
    solveset,
    sqrt,
)

n = Symbol("n")
m = Symbol("m")
r = Symbol("r", real=True)
x = Symbol("x", real=True)

INTEGERS = range(-15, 16)
BASES = {
    S.Integers: lambda k: True,
    S.Naturals: lambda k: k >= 1,
    S.Naturals0: lambda k: k >= 0,
    Range(4, -oo, -3): lambda k: k <= 4 and k % 3 == 1,
    Range(-oo, 5, 2): lambda k: k < 5 and k % 2 == 1,
    Range(5, oo, 4): lambda k: k >= 5 and k % 4 == 1,
}
INTERVALS = [
    Interval.open(0, oo),
    Interval(0, oo),
    Interval.open(-oo, 0),
    Interval(-oo, 0),
    Interval(-3, oo),
    Interval.open(-oo, sp.Rational(5, 2)),
    Interval(-1, 1),
    Interval.Ropen(1, 20),
    Interval.Lopen(-9, -3),
    Interval(pi, oo),
]
# Intersections with these have a closed form.
CLOSED = [
    3 * n,
    -3 * n,
    2 * pi * n + 1,
    5 - sqrt(2) * n,
    n / 2 + sp.Rational(1, 3),
    n**3,
    2 - n**3,
    log(n),
    3 - log(n),
    sp.asinh(2 * pi * r + pi / 12),
    sp.atan(r / 3) * 4,
    I * n + 4,
    n + I,
]
# These may stay an `Intersection`, but not become wrong.
OTHERS = [
    1 / n,
    (n + 1) / (n - 3),
    sqrt(n),
    sqrt(n + 3) - 2,
    n**2,
    abs(n),
    log(n) ** 2,
    2**r,
    4 - sp.exp(-r),
    (n**2 + 1) / n,
    n * (1 + I),
]


def number(value):
    return complex(sp.N(value, 20))


def in_interval(value, interval):
    """The comparison of numbers, without the sets of the library."""
    value = number(value)
    if abs(value.imag) > 1e-12:
        return False
    position = []
    for end in (interval.start, interval.end):
        if end.is_infinite:
            position.append(-1 if end == oo else 1)
        else:
            end = number(end).real
            distance = value.real - end
            position.append(0 if abs(distance) <= 1e-12 * abs(end) else distance)
    low, high = position
    return (low > 0 or low == 0 and not interval.left_open) and (
        high < 0 or high == 0 and not interval.right_open
    )


def elements(result):
    """The first elements of a set, as numbers."""
    if result is S.EmptySet:
        return []
    if isinstance(result, FiniteSet):
        return [number(e) for e in result]
    if isinstance(result, sp.Union):
        return [e for part in result.args for e in elements(part)]
    if isinstance(result, Range):
        first = result.start if result.start.is_finite else result.stop - result.step
        step = result.step if result.start.is_finite else -result.step
        count = 200 if result.size == oo else int(result.size)
        return [complex(int(first + k * step)) for k in range(min(count, 200))]
    assert isinstance(result, ImageSet)
    [parameter] = result.lamda.variables
    base = result.base_set
    if base in (S.Integers, S.Naturals, S.Naturals0):
        numbers = [complex(k) for k in range(-35, 36) if BASES[base](k)]
    else:
        numbers = elements(base)
    values = (result.lamda.expr.subs(parameter, int(k.real)) for k in numbers)
    return [number(v) for v in values if v.is_finite]


def check(expression, base, interval, closed):
    [parameter] = expression.free_symbols
    image = ImageSet(Lambda(parameter, expression), base)
    result = image.intersect(interval)
    if isinstance(result, Intersection):
        assert not closed, (expression, base, interval)
        assert set(result.args) == {image, interval}
        return
    found = elements(result)
    assert all(abs(e.imag) < 1e-12 for e in found)
    assert all(in_interval(sp.Float(e.real, 17), interval) for e in found[:20])
    for k in INTEGERS:
        value = expression.subs(parameter, k)
        if BASES[base](k) and value.is_finite and in_interval(value, interval):
            there = any(abs(number(value) - e) < 1e-9 for e in found)
            assert there, (expression, base, interval, result, value)


@pytest.mark.parametrize("expression", CLOSED, ids=str)
def test_parts_of_images_in_closed_form(expression):
    for base in BASES:
        for interval in INTERVALS:
            check(expression, base, interval, closed=True)


@pytest.mark.parametrize("expression", OTHERS, ids=str)
def test_parts_of_other_images(expression):
    for base in BASES:
        for interval in INTERVALS:
            check(expression, base, interval, closed=False)


def test_half_lines():
    multiples = ImageSet(Lambda(n, 3 * n), S.Integers)
    positive = Interval.open(0, oo)
    assert multiples.intersect(positive) == ImageSet(Lambda(n, 3 * n + 3), Range(0, oo))
    assert multiples.intersect(Interval(0, oo)) == ImageSet(
        Lambda(n, 3 * n), Range(0, oo)
    )
    assert multiples.is_disjoint(positive) is False
    assert multiples.is_disjoint(Interval(1, 2)) is True


def test_a_symbolic_slope_needs_a_sign():
    a = Symbol("a", positive=True)
    b = Symbol("b", real=True)
    positive = Interval.open(0, oo)
    assert ImageSet(Lambda(n, a * n), S.Integers).intersect(positive) == ImageSet(
        Lambda(n, a * n + a), Range(0, oo)
    )
    for expression in (b * n, a * n + b, n + Symbol("c")):
        image = ImageSet(Lambda(n, expression), S.Integers)
        assert image.intersect(positive) == Intersection(
            image, positive, evaluate=False
        )


def test_a_long_part_is_not_listed():
    part = ImageSet(Lambda(n, log(n)), S.Integers).intersect(Interval(1, 20))
    assert isinstance(part, ImageSet)
    assert part.base_set == Range(3, sp.floor(sp.exp(20)) + 1)


def test_real_parts():
    def real(expression, base, parameter=n):
        return ImageSet(Lambda(parameter, expression), base).intersect(S.Reals)

    assert real(sqrt(n), S.Integers) == ImageSet(Lambda(n, sqrt(n)), Range(0, oo))
    # What the name of the parameter assumes is not true for the base set.
    p = Symbol("p", positive=True)
    assert real(I * p, S.Integers, p) == FiniteSet(0)
    # n = -I gives 0.
    assert real(n + I, S.Complexes) is not S.EmptySet


def test_complex_images_have_no_integers_or_need_two_equations():
    image = ImageSet(Lambda(n, n + I), S.Integers)
    other = ImageSet(Lambda(m, 2 * m), S.Integers)
    for real in (S.Integers, other):
        assert image.intersect(real).contains(1 + I) != True
    first = ImageSet(Lambda(n, 2 * I * pi * n), S.Integers)
    second = ImageSet(Lambda(m, 3 * I * pi * m), S.Integers)
    assert first.intersect(second).dummy_eq(
        ImageSet(Lambda(n, 6 * I * pi * n), S.Integers)
    )


def test_membership_of_values_that_are_not_real():
    def contains(expression, value):
        return ImageSet(Lambda(n, expression), S.Integers).contains(value)

    assert contains(sqrt(n), 2 * sqrt(3) * I) == True
    assert contains(sqrt(n), I / 2) == False
    assert contains(log(n), log(7) + I * pi) == True
    assert contains(log(n) ** 2, -(pi**2)) == True


@pytest.mark.parametrize(
    "domain", [Interval.open(0, oo), Interval(0, oo), Interval.open(-oo, 0)], ids=str
)
def test_periodic_solutions_on_half_lines(domain):
    solutions = solveset(sp.sin(x), x, domain)
    for k in range(-5, 6):
        assert bool(solutions.contains(k * pi)) == in_interval(k * pi, domain)
