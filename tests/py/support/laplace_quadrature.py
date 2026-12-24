"""The defining integral of a Laplace transform by composite Gauss quadrature."""

import cmath
import math
from functools import lru_cache

import sympy_bela.sympy as s


@lru_cache(None)
def nodes(end, panels=24, order=10):
    """Nodes and weights in u for the integral over t = u**2, 0 < t < end."""
    rule = []
    for k in range(1, order + 1):
        x = math.cos(math.pi * (k - 0.25) / (order + 0.5))
        for _ in range(8):
            low, high = 1.0, x
            for m in range(2, order + 1):
                low, high = high, ((2 * m - 1) * x * high - (m - 1) * low) / m
            slope = order * (x * high - low) / (x * x - 1)
            x -= high / slope
        rule.append((x, 2 / ((1 - x * x) * slope**2)))
    # Panels shrink toward 0, where the rows have their singularities.
    edges = [end**0.5 * (k / panels) ** 4 for k in range(panels + 1)]
    return [
        ((a + b) / 2 + (b - a) / 2 * x, (b - a) / 2 * w)
        for a, b in zip(edges, edges[1:])
        for x, w in rule
    ]


def laplace_integrals(f, t, points, end):
    """The defining integral of f at the given s, cut off at t = end."""
    value = s.lambdify(t, f, "mpmath")
    samples = [(u * u, 2 * u * w * complex(value(u * u))) for u, w in nodes(end)]
    return [
        sum(v * cmath.exp(-complex(p) * x) for x, v in samples) for p in points
    ]
