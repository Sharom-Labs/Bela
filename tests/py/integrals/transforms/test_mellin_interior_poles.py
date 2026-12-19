"""Mellin integration does not confuse an interior pole with a principal value."""

import sys

import sympy_bela.sympy as s
import pytest

from just.benchmarks.speed_counters import delta, reader, stamp


@pytest.mark.parametrize("slope, offset, order", [(-1, 1, 1), (2, -3, 2)])
def test_mellin_transform_declines_interior_poles_without_quadrature(
    slope, offset, order
):
    x, z = s.symbols("x z")
    f = (slope * x + offset) ** -order
    read = reader()
    start = stamp(read)
    held = s.mellin_transform(f, x, z)
    work = delta(start, read)["instructions"]
    assert held == s.MellinTransform(f, x, z)
    with pytest.raises(TypeError, match="non-iterable MellinTransform"):
        _, _, _ = held
    if sys.platform == "darwin":
        # An affine-pole rejection needs no general-purpose definite integration.
        assert work < 100_000_000


def test_mellin_transform_with_pole_outside_the_contour_still_converges():
    x, z = s.symbols("x z")
    value, strip, condition = s.mellin_transform(1 / (x + 1), x, z)
    assert strip == (0, 1)
    assert condition == s.true
    assert value.subs(z, s.S.Half).simplify() == s.pi
