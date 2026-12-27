"""Positive-even zeta uses the single Bernoulli-number evaluator."""

import sys

import pytest
import sympy
import sympy_bela.sympy as sympy_bela


@pytest.mark.parametrize("n", [2, 10, 100, 1000, 10000, 20736])
@pytest.mark.parametrize("function", ["zeta", "dirichlet_eta"])
@pytest.mark.parametrize("limit", [0, 4300])
def test_zeta_large_even(n, function, limit, sympy_reference):
    def run(module):
        try:
            value = getattr(module, function)(n)
            return module.srepr(value), module.srepr(value.evalf(20))
        except Exception as error:  # noqa: BLE001 - compare the error
            return type(error).__name__, str(error)

    previous = sys.get_int_max_str_digits()
    try:
        sys.set_int_max_str_digits(limit)
        expected = sympy_reference.expected_value(
            (n, function, limit), lambda: run(sympy)
        )
        assert run(sympy_bela) == expected
    finally:
        sys.set_int_max_str_digits(previous)


@pytest.mark.timeout(3)
@pytest.mark.parametrize("order", [10**6, 10**30])
def test_large_even_order_can_be_evaluated_without_expanding(order):
    # The whole tail is bounded by 2**-order + 2**(1-order)/(order-1).
    z = sympy_bela.zeta(order)
    assert z.func == sympy_bela.zeta
    assert z.evalf(25) == sympy_bela.Float(1, 25)
