"""Orders and torsion on general Weierstrass curves (SymPy compares only the y
coordinate of 2*P, and takes y = 0 for order 2)."""

from fractions import Fraction

import pytest
from sympy_bela.sympy import oo
from sympy_bela.sympy.ntheory.elliptic_curve import EllipticCurve

# a4, a6, a1, a2, a3 and the size of the torsion group, one curve for each
# group of Mazur's theorem that is found here (standard tables of curves).
TORSION = [
    ((-3, 3), 1),
    ((-10, -20, 0, -1, 1), 5),
    ((0, 0, 0, -1, 1), 5),
    ((0, 1), 6),
    ((-1, 0, 0, 0, 1), 1),
    ((-1, 0), 4),
    ((-4, 0), 4),
    ((4, 0), 4),
    ((-43, 166), 7),
    ((4, -6, 1, 0, 1), 6),
    ((-10, -10, 1, 1, 1), 8),
    ((-1, 0, 1, 0, 0), None),
]


def coordinates(p):
    if p.z == 0:
        return None
    return Fraction(str(p.x)) / Fraction(str(p.z)), Fraction(str(p.y)) / Fraction(str(p.z))


@pytest.mark.parametrize(("curve", "size"), TORSION)
def test_torsion_group(curve, size):
    points = EllipticCurve(*curve).torsion_points()
    found = {coordinates(p) for p in points}
    assert len(found) == len(points)
    if size is not None:
        assert len(points) == size
    for p in points:
        n = p.order()
        assert n != oo and coordinates(p * n) is None
        assert all(coordinates(p * k) is not None for k in range(1, n))
        # A group: closed under addition.
        assert all(coordinates(p + q) in found for q in points)


def test_infinite_order():
    p = EllipticCurve(-3, 3)(1, 1)
    assert p.order() == oo


@pytest.mark.parametrize(
    "curve", [(1, 0), (2, 3), (1, 1, 1, 0, 1), (0, 1, 0, 1, 1)]
)
def test_order_divides_the_number_of_points(curve):
    e = EllipticCurve(*curve, modulus=19)
    assert e.order == len(e.points()) + 1
    for point in sorted(e.points()):
        p = e(*point)
        n = p.order()
        assert e.order % n == 0
        assert (p * n).z == 0
        assert all((p * k).z != 0 for k in range(1, n))
