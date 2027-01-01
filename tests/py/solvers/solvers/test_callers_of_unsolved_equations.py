"""Functions that use `solve` say so where it can't solve their equations."""

import pytest
from sympy_bela.sympy import (
    Curve,
    Ellipse,
    Heaviside,
    Lambda,
    Plane,
    Poly,
    Polygon,
    Rational,
    Segment,
    SingularityFunction,
    exp,
    sin,
    sqrt,
    symbols,
)
from sympy_bela.sympy.diffgeom import CoordSystem, Manifold, Patch
from sympy_bela.sympy.physics.continuum_mechanics.beam import Beam
from sympy_bela.sympy.polys.partfrac import apart_undetermined_coeffs
from sympy_bela.sympy.simplify.simplify import nthroot

t, u, x = symbols("t u x")
a, b = symbols("a b")


def test_a_point_on_a_curve():
    curve = Curve((t + sin(t), t * exp(t)), (t, 0, 2))
    with pytest.raises(NotImplementedError, match="points that are asked for"):
        curve.parameter_value((1, 2), t)
    # Every coordinate counts, also where only one can be solved.
    with pytest.raises(ValueError, match="not on Curve"):
        Curve((t + sin(t), t), (t, 0, 2)).parameter_value((1, a), t)
    with pytest.raises(ValueError, match="not on Curve"):
        Curve((t + sin(t), t**2), (t, 0, 2)).parameter_value((1, 2), t)


def test_points_that_are_found():
    assert Segment((0, 0), (a, b)).parameter_value((a / 2, b / 2), t) == {
        t: Rational(1, 2)
    }
    assert Ellipse((0, 0), 2, 1).parameter_value((2, 0), t) == {t: 0}
    square = Polygon((0, 0), (1, 0), (1, 1), (0, 1))
    assert square.parameter_value((1, Rational(1, 2)), t) == {t: Rational(3, 8)}
    plane = Plane((0, 0, 0), (0, 0, 1))
    assert plane.parameter_value((1, 2, 0), u, t) == {t: 2, u: 1}


def test_an_inverse_transformation():
    r, s, p, q = symbols("r s p q", real=True)
    patch = Patch("P", Manifold("M", 2))
    relations = {("A", "B"): Lambda((r, s), (r + sin(r), s * exp(s) + r))}
    first = CoordSystem("A", patch, (r, s), relations)
    second = CoordSystem("B", patch, (p, q), relations)
    with pytest.raises(
        NotImplementedError, match="Cannot solve inverse relation from A to B"
    ):
        second.transformation(first)


def test_the_largest_moment_of_a_beam():
    load = symbols("load", positive=True)
    first, second = symbols("R1 R2")
    beam = Beam(4, *symbols("E I"))
    for value, start, order in [
        (first, 0, -1),
        (second, 4, -1),
        (-load, 0, 4),
        (7, 0, 1),
        (-1, 0, 0),
    ]:
        beam.apply_load(value, start, order)
    beam.solve_for_reaction_loads(first, second)
    # It was 0 on the whole beam.
    with pytest.raises(NotImplementedError):
        beam.max_bmoment()


def test_what_stays_as_it_is():
    step = Heaviside(x + sin(x) - 1)
    assert step.rewrite(SingularityFunction) == step
    assert Heaviside(x - 2).rewrite(SingularityFunction) == SingularityFunction(x, 2, 0)
    assert nthroot(7 + 5 * sqrt(2), 3) == 1 + sqrt(2)
    parts = apart_undetermined_coeffs(Poly(1, x), Poly(x * (x + 1), x))
    assert parts == 1 / x - 1 / (x + 1)
