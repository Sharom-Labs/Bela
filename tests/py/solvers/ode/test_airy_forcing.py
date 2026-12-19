"""The Airy operator match must retain the original forcing."""

import pytest
import sympy as oracle
import sympy_bela.sympy as s
from sympy_bela.sympy.solvers.ode.ode import dsolve_native


@pytest.mark.parametrize("solve", [s.dsolve, dsolve_native])
@pytest.mark.parametrize("sign", [-1, 1])
def test_airy_quadrature_retains_forcing(solve, sign):
    x = s.Symbol("x")
    y = s.Function("y")(x)
    ode = y.diff(x, 2) + sign * x * y - s.sin(x)
    candidate = solve(ode, y)
    assert candidate.lhs == y
    assert candidate.rhs.has(s.Integral)
    # Differentiate the returned expression, leaving the primitives inert.
    u = candidate.rhs
    raw_residual = s.expand(u.diff(x, 2) + sign * x * u - s.sin(x))
    # Arb-independent exact special-function reduction: the Airy Wronskian
    # is 1/pi with respect to its argument (DLMF 9.2.7).
    z = -sign * x
    wronskian = s.airyai(z) * s.airybiprime(z) - s.airyaiprime(z) * s.airybi(z)
    assert s.expand(raw_residual - s.sin(x) * (s.pi * wronskian - 1)) == 0
    assert abs(
        oracle.sympify(str(raw_residual.subs(x, 1))).evalf(60)
    ) < oracle.Rational(1, 10**50)
