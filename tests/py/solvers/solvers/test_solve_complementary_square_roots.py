"""Solve a principal angle from complementary square roots without expanding it."""

import math

import sympy_bela.sympy as s
import pytest


def test_same_longitude_distance_equation():
    latitude = s.Symbol("latitude")
    start = s.rad(38.0)
    u = s.sin((latitude - start) / 2) ** 2
    eq = 7900 * s.atan2(s.sqrt(u), s.sqrt(1 - u)) - 5.0
    roots = s.solve(eq, latitude)
    assert len(roots) >= 2
    at = math.radians(38)
    forward_and_backward = set()
    for root in roots:
        latitude_delta = math.remainder(float(root.evalf()) - at, 2 * math.pi)
        assert 3950 * abs(latitude_delta) == pytest.approx(5)
        forward_and_backward.add(math.copysign(1, latitude_delta))
    assert forward_and_backward == {-1, 1}
