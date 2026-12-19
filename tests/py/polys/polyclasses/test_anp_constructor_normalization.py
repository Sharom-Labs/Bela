"""ANP inputs represent quotient-ring elements, not unreduced polynomials."""

import random
from fractions import Fraction

import pytest
import sympy_bela.sympy as s
from sympy_bela.sympy.polys.polyclasses import ANP, DMP


def strip(values):
    values = list(values)
    while values and not values[0]:
        values.pop(0)
    return values


def remainder(values, modulus):
    values, modulus = strip(values), strip(modulus)
    while values and len(values) >= len(modulus):
        quotient = values[0] / modulus[0]
        values[: len(modulus)] = [a - quotient * b for a, b in zip(values, modulus)]
        values = strip(values)
    return values


def representation(coefficients, style, domain):
    values = [
        domain(v.numerator)
        if v.denominator == 1
        else domain(v.numerator, v.denominator)
        for v in coefficients
    ]
    if style == "list":
        return values
    if style == "dmp":
        return DMP(values, domain, 0)
    return {
        (len(values) - i - 1 if style == "intdict" else (len(values) - i - 1,)): value
        for i, value in enumerate(values)
    }


@pytest.mark.parametrize("seed", range(16))
@pytest.mark.parametrize("style", ["list", "intdict", "tupledict", "dmp"])
def test_constructor_remainder_matches_independent_fraction_division(seed, style):
    rng = random.Random(seed)
    degree = 2 + seed % 3
    modulus = [Fraction(1)] + [Fraction(rng.randint(-5, 5)) for _ in range(degree)]
    coefficients = [
        Fraction(rng.randint(-9, 9), rng.randint(1, 5)) for _ in range(seed % 9)
    ]
    expected = remainder(coefficients, modulus)
    result = ANP(
        representation(coefficients, style, s.QQ),
        [s.QQ(c.numerator, c.denominator) for c in modulus],
        s.QQ,
    )
    assert [Fraction(str(c)) for c in result.to_list()] == expected
    assert bool(result) == bool(expected)
    assert [Fraction(str(c)) for c in result.mod_to_list()] == modulus
    again = ANP(result.to_DMP(), result.mod_to_DMP(), s.QQ)
    assert again == result


@pytest.mark.parametrize("style", ["list", "intdict", "tupledict", "dmp"])
def test_defining_polynomial_is_the_zero_element(style):
    modulus = [Fraction(1), Fraction(0), Fraction(-2)]
    result = ANP(representation(modulus, style, s.QQ), [1, 0, -2], s.QQ)
    zero = ANP([], [1, 0, -2], s.QQ)
    assert result.to_list() == []
    assert not result
    assert result == zero
    assert result + ANP([1], [1, 0, -2], s.QQ) == ANP([1], [1, 0, -2], s.QQ)


def test_scalar_and_empty_inputs_remain_canonical():
    for value in [0, 1, -2, s.QQ(2, 3)]:
        result = ANP(value, [1, 0, -2], s.QQ)
        assert result.to_list() == ([] if value == 0 else [s.QQ(value)])
    assert ANP({}, [1, 0, -2], s.QQ).to_list() == []


@pytest.mark.parametrize("prime", [5, 7])
@pytest.mark.parametrize("style", ["list", "intdict", "tupledict", "dmp"])
def test_nonmonic_modulus_over_finite_fields(prime, style):
    field = s.GF(prime)
    coefficients = [Fraction(v) for v in [3, 7, 5, 11]]
    result = ANP(representation(coefficients, style, field), [2, 0, 4], field)
    # x**2 == -2, hence 3*x**3 + 7*x**2 + 5*x + 11 == -x - 3.
    assert [int(value) % prime for value in result.to_list()] == [prime - 1, prime - 3]


def test_large_exact_multiple_and_raw_internal_constructor_contract():
    huge = (1 << 521) + 1
    assert ANP({(8,): huge, (0,): -16 * huge}, [1, 0, -2], s.QQ).to_list() == []
    modulus = DMP([1, 0, -2], s.QQ, 0)
    raw = ANP.new(modulus, modulus, s.QQ)
    assert raw.to_list() == [s.QQ(1), s.QQ(0), s.QQ(-2)]
    assert ANP(modulus, modulus, s.QQ).to_list() == []


@pytest.mark.parametrize("bad_key", [(), (1, 2)])
def test_multivariate_or_missing_exponents_are_rejected(bad_key):
    with pytest.raises(ValueError):
        ANP({bad_key: 1}, [1, 0, -2], s.QQ)


@pytest.mark.parametrize("leading_zeros", [[], [0, 0]])
def test_anp_zero_retains_integer_modulus_entries(leading_zeros):
    modulus = [-2, 0, 1]
    zero = ANP.zero(leading_zeros + modulus, s.QQ)
    assert repr(zero) == "ANP([], [-2, 0, 1], QQ)"
    for coefficients in (zero.mod, zero.mod_to_list(), zero.mod_to_DMP().to_list()):
        assert coefficients == modulus
        assert all(type(coefficient) is int for coefficient in coefficients)
    one = ANP.one(s.QQ.map(modulus), s.QQ)
    assert zero + one == one
    canonical_zero = ANP.zero(s.QQ.map(modulus), s.QQ)
    assert zero == canonical_zero
    assert hash(zero) == hash(canonical_zero)
