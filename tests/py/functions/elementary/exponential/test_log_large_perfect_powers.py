"""Large integer log expansion uses exact prime-valuation bounds."""

import sys

import pytest
import sympy
import sympy_bela.sympy as sympy_bela


@pytest.mark.parametrize("n", [100, 1000, 3124])
@pytest.mark.parametrize("power", [1, 6, 5])
def test_log_large_perfect_powers(n, power):
    previous = sys.get_int_max_str_digits()
    try:
        sys.set_int_max_str_digits(0)

        def run(module):
            integer = module.factorial(n) ** power
            return module.srepr(module.expand_log(module.log(integer)))

        assert run(sympy_bela) == run(sympy)
    finally:
        sys.set_int_max_str_digits(previous)


@pytest.mark.timeout(5)
def test_log_of_large_exact_integer_only_needs_its_sign():
    # A known Mersenne prime: no small divisor can make an accidental
    # primality test cheap. The real log is independent of primality.
    n = sympy_bela.Integer((1 << 44497) - 1)
    log_n = sympy_bela.log(n, evaluate=False)
    assert sympy_bela.log(n) == log_n
    assert sympy_bela.log(-n) == log_n + sympy_bela.I * sympy_bela.pi
