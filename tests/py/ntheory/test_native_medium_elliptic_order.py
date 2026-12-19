"""Shared-table operations of medium_elliptic_order (scaffolded by just/native/new_op.py)."""

import importlib

import pytest
import sympy_bela.sympy as sympy_bela


def test_rational_point_order():
    cls = importlib.import_module("sympy_bela.sympy.ntheory.elliptic_curve").EllipticCurve
    assert cls(0, 1)(2, 3).order() == 6


@pytest.mark.parametrize("modulus", [5, 7, 11])
def test_every_affine_point_over_small_fields(modulus):
    expected = importlib.import_module("sympy.ntheory.elliptic_curve").EllipticCurve(
        1, 1, modulus=modulus
    )
    actual = importlib.import_module(
        "sympy_bela.sympy.ntheory.elliptic_curve"
    ).EllipticCurve(1, 1, modulus=modulus)
    for x in range(modulus):
        for y in range(modulus):
            if (y * y - x * x * x - x - 1) % modulus == 0:
                result = actual(x, y).order()
                assert type(result) is int
                assert result == expected(x, y).order()


def test_infinite_and_two_torsion_order():
    cls = importlib.import_module("sympy_bela.sympy.ntheory.elliptic_curve").EllipticCurve
    assert cls(-1, 1)(0, 1).order() is sympy_bela.oo
    assert cls(-1, 0)(0, 0).order() == 2


def test_long_order_preserves_runtime_interrupt():
    import signal
    import subprocess
    import sys

    if not hasattr(signal, "setitimer"):
        pytest.skip("POSIX interval timer required")
    code = """
import signal
from sympy_bela.sympy.ntheory.elliptic_curve import EllipticCurve
point = EllipticCurve(1,1,modulus=2305843009213693951)(0,1)
def stop(*args):
    raise KeyboardInterrupt('cancel order')
signal.signal(signal.SIGALRM, stop)
signal.setitimer(signal.ITIMER_REAL,0.1)
try:
    point.order()
except KeyboardInterrupt as error:
    assert str(error) == 'cancel order'
    print('interrupted')
else:
    raise AssertionError('large order unexpectedly completed')
"""
    result = subprocess.run(
        [sys.executable, "-c", code],
        capture_output=True,
        text=True,
        timeout=15,
        check=True,
    )
    assert result.stdout.strip() == "interrupted"
