"""Integrals whose answer must not need what an earlier call left in the caches."""

import subprocess
import sys

import pytest

INTEGRANDS = [
    # Open on a first call in 0.1.5, and answered by a second one.
    "(a + b*acsch(c*x))/(d + e*x**2)**2",
]


@pytest.mark.slow
@pytest.mark.parametrize("integrand", INTEGRANDS)
def test_the_first_call_of_a_process_answers(integrand):
    program = (
        "from sympy_bela.sympy import Integral, Symbol, integrate, sympify\n"
        f"print(integrate(sympify({integrand!r}), Symbol('x')).has(Integral))"
    )
    done = subprocess.run(
        [sys.executable, "-c", program], capture_output=True, text=True, timeout=120, check=False
    )
    assert done.stdout.strip() == "False", done.stderr[-500:]
