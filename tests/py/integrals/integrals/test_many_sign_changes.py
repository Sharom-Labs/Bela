"""Integrands that change their form many times inside of the range."""

import subprocess
import sys

import pytest
from sympy_bela.sympy import Abs, Max, Rational, cos, integrate, pi, sign, sin, sqrt, symbols

x = symbols("x")


# Between multiples of pi/m, Abs(sin(m*x)) encloses 2/m.
@pytest.mark.parametrize(
    "f, low, high, value",
    [
        (Abs(sin(4 * x)), 0, 7, Rational(17, 4) - cos(28) / 4),
        (Abs(sin(3 * x)), -2, 5, 4 + cos(6) / 3 - cos(15) / 3),
        (Abs(sin(5 * x)), 0, 2 * pi, 4),
        (Abs(cos(4 * x)), 0, 7, Rational(9, 2) - sin(28) / 4),
        (Abs(cos(5 * x)), 0, 2 * pi, 4),
        (Abs(sin(7 * x)), 0, 30, 19 - cos(210) / 7),
        (sign(sin(3 * x)), 0, 10, 10 * pi / 3 - 10),
        (Max(sin(x), cos(x)), 0, 20 * pi, 20 * sqrt(2)),
        # Written out: x*(x**2 - 1)*(x**2 - 4)*(x**2 - 9) is odd.
        (Abs(x * (x**2 - 1) * (x**2 - 4) * (x**2 - 9)), -3, 3, None),
    ],
    ids=str,
)
def test_value(f, low, high, value):
    found = integrate(f, (x, low, high))
    if value is None:
        g = f.args[0]
        signs = [(0, 1, -1), (1, 2, 1), (2, 3, -1)]
        value = 2 * sum(s * integrate(g, (x, a, b)) for a, b, s in signs)
    assert (found - value).expand() == 0


CODE = """
import signal, sys, time
from sympy_bela.sympy import And, Or, symbols, to_dnf
signal.signal(signal.SIGALRM, signal.default_int_handler)
signal.setitimer(signal.ITIMER_REAL, 0.2)
try:
    to_dnf(And(*[Or(*symbols(f"a{i} b{i}")) for i in range(40)]))
except KeyboardInterrupt:
    print("interrupted")
"""


@pytest.mark.skipif(sys.platform == "win32", reason="needs a timer signal")
def test_interrupt_ends_a_normal_form():
    result = subprocess.run(
        [sys.executable, "-c", CODE], check=False, capture_output=True, text=True, timeout=30
    )
    assert result.stdout.split() == ["interrupted"], result.stderr
