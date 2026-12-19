"""Prime cache validation remains strict; partial Fermat factors are not cached."""

import pytest
import sympy
import sympy_bela.sympy as sympy_bela


@pytest.mark.parametrize("denominator", [2**32 + 1, 2**64 - 1, 2**64 + 1, 2**64 + 3])
@pytest.mark.parametrize("operation", ["fraction", "product", "negative_product"])
def test_power_factor_cache_validation(denominator, operation):
    def run(module):
        try:
            d = module.Integer(denominator)
            if operation == "fraction":
                value = module.sqrt(1 / d + module.Rational(1, 2))
            else:
                n = d * (d + 2)
                if operation == "negative_product":
                    n = -n
                value = module.sqrt(n)
            return module.srepr(value)
        except Exception as error:  # noqa: BLE001 - compare the error
            return type(error).__name__, str(error)

    # factor_cache is process-global: earlier tests in this worker may have
    # factored these numbers in only one of the libraries.
    sympy.factor_cache.cache_clear()
    sympy_bela.factor_cache.cache_clear()
    expected = run(sympy)
    if denominator == 2**64 + 1:
        # #28624: partial Fermat factors need not be prime. The old error is
        # not a valid rejection of an ordinary positive/negative radical.
        n = denominator * (denominator + 2)
        radical = f"Pow(Integer({n}), Rational(1, 2))"
        if operation == "fraction":
            expected = (
                f"Mul(Rational(1, {2 * denominator}), "
                f"Pow(Integer({2 * n}), Rational(1, 2)))"
            )
        elif operation == "product":
            expected = radical
        else:
            # Preserve 1.14 srepr ordering; master's unsorted args are a
            # separate deferred printer retarget, not this math correction.
            expected = f"Mul({radical}, I)"
    assert run(sympy_bela) == expected
    assert run(sympy_bela) == expected  # failures and successful cache hits must agree
