"""#28624 / TSV1832: limited factors are valid residuals, not prime proofs."""

from fractions import Fraction

import pytest
import sympy_bela.sympy as s


def test_original_fuzz_radical_and_integral_have_exact_master_values():
    d = 18446744073709551617
    n = 680564733841876927074323167453212835846
    assert d == 274177 * 67280421310721  # independent composite certificate
    assert n == 2 * d * (d + 2)
    target = Fraction(1, d) + Fraction(1, 2)
    assert Fraction(n, (2 * d) ** 2) == target > 0
    s.factor_cache.cache_clear()
    x = s.Symbol("x")
    # Untouched original descriptor: sqrt(1/(2**64+1)+1/2), then integrate.
    value = (1 / s.Integer(d) + s.Rational(1, 2)) ** s.Rational(1, 2)
    actual = s.integrate(value, x)
    assert str(value) == (
        "sqrt(680564733841876927074323167453212835846)/36893488147419103234"
    )
    assert str(actual) == (
        "sqrt(680564733841876927074323167453212835846)*x/36893488147419103234"
    )
    # The mathematical result and str above match master exactly. Keep
    # 1.14's sorted srepr: #28253's unsorted printer is a deferred retarget.
    assert s.srepr(actual) == (
        "Mul(Rational(1, 36893488147419103234), "
        "Pow(Integer(680564733841876927074323167453212835846), Rational(1, 2)), "
        "Symbol('x'))"
    )
    assert value**2 == s.Rational(target.numerator, target.denominator)
    assert value.is_positive is True
    assert actual.diff(x) == value
    assert s.integrate(value, x) == actual


def test_complete_original_upstream_regression_with_partial_factors():
    n = 978188756923448938700236182276357436
    expected = {2: 2, 494517127261244783: 1, 494517127415229473: 1}
    product = 1
    for base, exponent in expected.items():
        product *= base**exponent
    assert product == n
    s.factor_cache.cache_clear()
    for _ in range(2):
        assert (
            s.factorint(n, limit=2**15, use_trial=True, use_rho=False, use_pm1=False)
            == expected
        )


def test_public_prime_cache_validation_is_not_weakened():
    s.factor_cache.cache_clear()
    d = 2**64 + 1
    with pytest.raises(ValueError, match="not a prime factor"):
        s.factor_cache.add(d * (d + 2), [d])
    with pytest.raises(ValueError, match="not a prime factor"):
        s.factor_cache[20] = 4
    s.factor_cache.add(100, [5, 2])
    assert s.factor_cache[100] == 5
    s.factor_cache.cache_clear()
