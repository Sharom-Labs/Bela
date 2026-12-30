"""A definite integral with an ordinary value has no polar number in it."""

import mpmath
import pytest
from sympy_bela.sympy import exp_polar, integrate, lambdify, log, polylog, symbols

x = symbols("x")


@pytest.mark.parametrize(
    "f, low, high",
    [(log(x) / (x - 1), 2, 5), (log(1 + x) / x, 1, 3), (log(1 + 2 * x) / x, 1, 4)],
    ids=str,
)
def test_dilogarithm_of_a_negative_number(f, low, high):
    found = integrate(f, (x, low, high))
    assert found.has(polylog) and not found.has(exp_polar)
    wanted = mpmath.quad(lambdify(x, f, "mpmath"), [low, high])
    assert abs(complex(found.n()) - complex(wanted)) < 1e-12
