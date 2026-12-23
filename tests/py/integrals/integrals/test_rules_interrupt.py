"""Ctrl-C stops `integrate` in the integration rules, in the check of their
answers, and in the methods after them."""

import subprocess
import sys

import pytest

CODE = """
import itertools, os, signal, threading, time
from sympy_bela.sympy import Symbol, integrate, symbols, sin, cos, sqrt, tan
a, b, c, d, e, m, n, x = symbols("a b c d e m n x")
f = INTEGRAND
signal.signal(signal.SIGINT, signal.default_int_handler)
integrate(1/(a + b*sin(x)), x)  # loads the rules
def interrupt():
    time.sleep(DELAY)
    os.kill(os.getpid(), signal.SIGINT)
threading.Thread(target=interrupt, daemon=True).start()
try:
    for i in itertools.count():
        integrate(f.subs(m, Symbol(f"m{i}")), x)
except KeyboardInterrupt:
    print("interrupted")
# The next integral is not affected.
assert integrate(cos(x), x) == sin(x)
print("fine")
"""


@pytest.mark.parametrize("delay", [0.02, 0.2])
@pytest.mark.parametrize(
    "integrand",
    [
        "(d + e*x**n)**2*(a + b*x**n + c*x**(2*n))**m",  # Appell functions
        "sqrt(a + b*sin(c + d*x))*(e + cos(c + d*x))**m/x",  # no rule applies
        "(a + b*tan(c + d*sqrt(x)))**m*x**n",
    ],
)
def test_interrupt_ends_integrate(integrand, delay):
    code = CODE.replace("DELAY", str(delay)).replace("INTEGRAND", integrand)
    result = subprocess.run(
        [sys.executable, "-c", code],
        check=False,
        capture_output=True,
        text=True,
        timeout=30,
    )
    assert result.stdout.split() == ["interrupted", "fine"], result.stderr
