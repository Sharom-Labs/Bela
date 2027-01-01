"""Integrals with an answer in ``owens_t``, beside the claim that there is no
elementary antiderivative.
"""

import pytest
from sympy_bela import owens_t
from sympy_bela.sympy import Integral, erf, exp, integrate, symbols
from sympy_bela.sympy.integrals.risch import NonElementaryIntegral

x = symbols("x")


@pytest.mark.parametrize("f", [exp(x**2) / (x + 1), exp(-(x**2)) * erf(x + 2)])
def test_an_answer_goes_before_the_claim(f):
    answer = integrate(f, x)
    assert answer.has(owens_t) and not answer.has(Integral)
    assert not hasattr(answer, "is_elementary")


def test_the_claim_is_about_elementary_functions():
    claim = integrate(exp(x**2) / (x + 1), x, risch=True)
    assert isinstance(claim, NonElementaryIntegral)
    assert claim.is_elementary is False
    assert claim.doit().has(owens_t)
    assert Integral(claim.function, x).is_elementary is None


def test_exponentials_of_linear_functions_need_no_owens_t():
    answer = integrate(exp(x) * erf(x + 1), x)
    assert not answer.has(Integral, owens_t)
