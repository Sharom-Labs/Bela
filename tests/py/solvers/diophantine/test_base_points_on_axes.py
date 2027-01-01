"""Ternary quadratic forms with a solution like (1, 0, 0), from which SymPy
finds no others."""

import itertools

import pytest
from sympy_bela.sympy import diophantine, symbols

x, y, z = symbols("x y z", integer=True)


@pytest.mark.parametrize(
    "form",
    [
        x * y + y * z + z * x,
        x * y - 3 * x * z + 2 * y * z,
        x**2 + x * y - y * z,
        x**2 + 2 * x * y + x * z + 3 * y * z,
        x**2 + x * y - 2 * y * z,
    ],
)
def test_parametric_solutions(form):
    (solution,) = diophantine(form)
    parameters = sorted(set().union(*(e.free_symbols for e in solution)), key=str)
    if form == x * y + y * z + z * x and len(parameters) == 3:
        # Fix the common scale for the projective check; test the scale
        # separately when comparing actual integer points.
        scale = next(p for p in parameters if all(e.diff(p, 2) == 0 for e in solution))
        solution = tuple(e.subs(scale, 1) for e in solution)
        parameters.remove(scale)
    assert len(parameters) == 2
    assert form.subs(dict(zip((x, y, z), solution)), simultaneous=True).expand() == 0
    # Up to a factor every small solution is one of the family.
    found = set()
    for values in itertools.product(range(-9, 10), repeat=2):
        point = [int(e.subs(dict(zip(parameters, values)))) for e in solution]
        found.add(direction(point))
    small = {
        direction(p)
        for p in itertools.product(range(-3, 4), repeat=3)
        if form.subs(dict(zip((x, y, z), p))) == 0
    }
    assert small <= found


def direction(point):
    from math import gcd

    g = gcd(*point)
    if g == 0:
        return (0, 0, 0)
    first = next(c for c in point if c)
    g = g if first > 0 else -g
    return tuple(c // g for c in point)


def test_symmetric_form_contains_signed_and_nonsquare_axis_points():
    (family,) = diophantine(x * y + y * z + z * x)
    params = sorted(set().union(*(e.free_symbols for e in family)), key=str)
    found = {
        tuple(int(e.subs(dict(zip(params, values)))) for e in family)
        for values in itertools.product(range(-3, 4), repeat=len(params))
    }
    assert {(-1, 0, 0), (0, 2, 0), (0, 0, -3), (2, 2, -1)} <= found
