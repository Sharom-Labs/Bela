"""Which ends belong to a set, whatever form they are written in, and images of sets."""

import pytest

from sympy_bela.sympy import (
    FiniteSet, ImageSet, Interval, Lambda, S, Symbol, Union, cos, exp, imageset, oo, sqrt,
)
from sympy_bela.sympy.calculus.singularities import is_monotonic

x = Symbol("x")
n = Symbol("n")
SAME = [(sqrt(3 + 2 * sqrt(2)), 1 + sqrt(2)), (S(1), S(1.0)), (2 * cos(S.Pi / 5), (1 + sqrt(5)) / 2)]


@pytest.mark.parametrize(("first", "second"), SAME, ids=str)
def test_a_union_keeps_a_gap_of_one_point(first, second):
    for a, b in ((first, second), (second, first)):
        union = Union(Interval.Ropen(0, a), Interval.Lopen(b, 5))
        assert union.contains(a) != S.true
        assert union.contains(S(1) / 2) == S.true and union.contains(4) == S.true
        for closed in (
            Union(Interval(0, a), Interval.Lopen(b, 5)),
            Union(Interval.Ropen(0, a), Interval(b, 5)),
        ):
            assert closed == Interval(0, 5)
        # The shared end is closed if either interval has it.
        assert Union(Interval(a, 5), Interval.open(b, 6)).contains(a) == S.true
        assert Union(Interval.open(a, 5), Interval(b, 6)).contains(b) == S.true
        assert Union(Interval(-5, a), Interval.open(-6, b)).contains(a) == S.true
        assert Union(Interval.open(-5, a), Interval.open(-6, b)).contains(a) == S.false


@pytest.mark.parametrize("step", [-3, -2, -1, 1, 2, 3])
def test_a_lattice_in_a_half_open_interval(step):
    lattice = ImageSet(Lambda(n, 1 + step * n), S.Integers)
    for interval in (Interval(-5, 7), Interval.Ropen(-5, 7), Interval.Lopen(-5, 7), Interval.open(-5, 7)):
        found = lattice.intersect(interval)
        assert found == FiniteSet(*(k for k in range(-5, 8) if (k - 1) % step == 0 and interval.contains(k) == S.true))


def test_images_without_an_interval():
    assert imageset(Lambda(x, 5), S.Naturals) == FiniteSet(5)
    assert imageset(Lambda(x, 5), S.Naturals0) == FiniteSet(5)
    image = imageset(x, sqrt(x), Interval(-1, 4))
    assert isinstance(image, ImageSet)
    assert imageset(x, sqrt(x), Interval(1, 4)) == Interval(1, 2)


@pytest.mark.parametrize(
    ("f", "interval", "expected"),
    [
        (x**3, S.Reals, True),
        (-(x**3), S.Reals, True),
        (x**2, Interval(0, 1), True),
        (x**2, Interval(-1, 1), False),
        (x**3 - x, S.Reals, False),
        (S(4), S.Reals, True),
        (1 / x, Interval(-1, 1), False),
        (exp(x), S.Reals, True),
    ],
    ids=str,
)
def test_a_flat_point_is_no_turning_point(f, interval, expected):
    assert is_monotonic(f, interval, x) is expected


def test_a_ray_with_an_end_of_unknown_finiteness():
    a = Symbol("a", extended_real=True)
    assert Union(Interval(1, oo), Interval(a, oo)).contains(1) == S.true
    assert Union(Interval(1, oo), Interval(sqrt(2), oo)) == Interval(1, oo)
