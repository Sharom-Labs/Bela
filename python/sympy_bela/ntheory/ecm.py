"""Lenstra's elliptic curve factorization on Montgomery curves (in Rust)."""

from __future__ import annotations

import sys

import sympy_bela._sympy_bela as _r

__all__ = ["Point", "ecm"]


class Point:
    """Montgomery form of Points in an elliptic curve.
    In this form, the addition and doubling of points
    does not need any y-coordinate information thus
    decreasing the number of operations.
    Using Montgomery form we try to perform point addition
    and doubling in least amount of multiplications.

    The elliptic curve used here is of the form
    (E : b*y**2*z = x**3 + a*x**2*z + x*z**2).
    The a_24 parameter is equal to (a + 2)/4.

    References
    ==========

    .. [1] Kris Gaj, Soonhak Kwon, Patrick Baier, Paul Kohlbrenner, Hoang Le, Mohammed Khaleeluddin, Ramakrishna Bachimanchi,
           Implementing the Elliptic Curve Method of Factoring in Reconfigurable Hardware,
           Cryptographic Hardware and Embedded Systems - CHES 2006 (2006), pp. 119-133,
           https://doi.org/10.1007/11894063_10
           https://www.hyperelliptic.org/tanja/SHARCS/talks06/Gaj.pdf

    """

    __hash__ = None


_r._native_install(Point, "ECMPoint")


def _ecm_one_factor(n, B1=10000, B2=100000, max_curve=200, seed=None):
    """A proper factor of ``n`` from up to ``max_curve`` curves, or None."""
    rv = _r.nt_ecm_one_factor(n, B1, B2, max_curve, seed or 0)
    return None if rv is None else int(rv)


ecm = _r._native_function("ecm", sys.modules[__name__])
