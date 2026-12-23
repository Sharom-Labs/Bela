"""Symbolic log integrals should return an antiderivative or decline safely."""

import os
import subprocess
import sys

import pytest
import sympy_bela.sympy as s


@pytest.mark.parametrize("exponent", ["m", "-m"])
def test_log_of_symbolic_power_integrates_without_crashing(exponent):
    # Keep a native crash from killing the test worker.
    code = f"""
import sympy_bela.sympy as s
f, m, x = s.symbols('f m x')
a = {exponent}
result = s.integrate(s.log(1 + f*x**a)/x, x)
assert result == -s.polylog(2, f*x**a*s.exp_polar(s.I*s.pi))/a, result
"""
    completed = subprocess.run(
        [sys.executable, "-c", code], env=dict(os.environ, BELA_THREADS="1"),
        capture_output=True, text=True, timeout=60,
    )
    assert completed.returncode == 0, completed.stderr


@pytest.mark.parametrize("options", [{}, {"manual": True}])
def test_product_of_logs_with_symbolic_exponents_can_decline(options):
    c, f, m, n, x = s.symbols("c f m n x")
    integrand = s.log(c * x**n) * s.log(1 + f * x**m) / x
    assert s.integrate(integrand, x, **options) == s.Integral(integrand, x)


def test_minimal_polynomial_ignores_a_factor_of_one():
    # 1/35 * 35**(33/35) has the factors 1 and 35**(-2/35); splitting off
    # the 1 repeated until the recursion limit.
    e = s.S(35) ** (s.Rational(33, 35) + 44 * s.I / 35) * s.exp_polar(s.I * s.pi) / 35
    with pytest.raises(s.NotAlgebraic):
        s.minimal_polynomial(e)
