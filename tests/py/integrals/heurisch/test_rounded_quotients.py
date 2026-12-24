"""heurisch on integrands with floats whose quotients don't cancel exactly."""

import pytest
import sympy_bela.sympy as sp
from sympy_bela.sympy.integrals.heurisch import heurisch, heurisch_wrapper

a, x = sp.symbols("a x")


@pytest.mark.parametrize("method", [heurisch, heurisch_wrapper])
@pytest.mark.parametrize(
    "integrand",
    [sp.log(a + 3.1 * x) / x, sp.log(a + 2.5 * x) / x, sp.log(a + 3.1 * x) / (x + 1.5)],
)
def test_no_answer_is_not_an_error(method, integrand):
    assert method(integrand, x) is None
