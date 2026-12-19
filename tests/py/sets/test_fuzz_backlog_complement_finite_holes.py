"""Proven point exclusion establishes containment in a punctured universe."""

import pytest
import sympy
import sympy_bela.sympy as sympy_bela


@pytest.mark.parametrize("holes", ["imaginary", "outside", "mixed", "open_endpoint"])
def test_interval_inside_universe_minus_finite_holes(holes):
    def observe(lib):
        interval = lib.Interval.Ropen(0, 1)
        points = {
            "imaginary": [lib.I],
            "outside": [-1, 2],
            "mixed": [lib.I, -1, 2],
            "open_endpoint": [1],
        }[holes]
        punctured = lib.Complement(lib.S.Complexes, lib.FiniteSet(*points))
        return (
            interval.is_subset(punctured),
            lib.srepr(lib.Complement(interval, punctured)),
            lib.srepr(lib.SymmetricDifference(interval, punctured)),
        )

    expected = observe(sympy)
    assert expected[:2] == (True, "EmptySet")
    assert observe(sympy_bela) == expected


@pytest.mark.parametrize("point", ["unknown", "inside", "closed_endpoint"])
def test_every_hole_must_be_proven_outside(point):
    def observe(lib):
        interval = lib.Interval(0, 1)
        hole = {
            "unknown": lib.Symbol("x"),
            "inside": lib.Rational(1, 2),
            "closed_endpoint": 1,
        }[point]
        punctured = lib.Complement(lib.S.Complexes, lib.FiniteSet(lib.I, hole))
        return interval.is_subset(punctured), lib.srepr(
            lib.Complement(interval, punctured)
        )

    expected = observe(sympy)
    assert expected[0] is not True
    assert observe(sympy_bela) == expected


def test_shrunk_symmetric_difference_with_open_endpoint_hole():
    # Project shrinker: 108 attempts from backlog record 1794872491:82.
    def observe(lib):
        punctured = lib.Complement(lib.S.Complexes, lib.FiniteSet(0))
        interval = lib.Interval.Ropen(-1, 0)
        return lib.srepr(
            lib.Intersection(
                lib.SymmetricDifference(punctured, interval), lib.S.Complexes
            )
        )

    assert observe(sympy_bela) == observe(sympy)


def test_original_imaginary_hole_symmetric_difference():
    def observe(lib):
        punctured = lib.Complement(lib.S.Complexes, lib.FiniteSet(lib.I))
        interval = lib.Union(
            lib.Interval.Ropen(-1, lib.Rational(7, 3)), lib.FiniteSet()
        )
        universe = lib.Union(lib.S.Complexes, lib.Interval(2, 5))
        return lib.srepr(
            lib.Intersection(lib.SymmetricDifference(punctured, interval), universe)
        )

    assert observe(sympy_bela) == observe(sympy)


def test_containment_in_universe_is_also_required():
    for lib in (sympy, sympy_bela):
        interval = lib.Interval(0, 1)
        punctured = lib.Complement(lib.S.Integers, lib.FiniteSet(lib.I))
        assert interval.is_subset(punctured) is not True
