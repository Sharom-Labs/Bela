"""Root algorithms remain exact across native modular-power width boundaries."""

import pytest
import sympy
from sympy_bela.sympy.ntheory.residue_ntheory import nthroot_mod


@pytest.mark.parametrize(
    "prime",
    [
        (1 << 32) - 5,
        (1 << 32) + 15,
        (1 << 63) - 25,
        (1 << 63) + 29,
        (1 << 64) - 59,
        (1 << 64) + 13,
    ],
)
def test_prime_roots_across_word_boundaries(prime):
    assert sympy.isprime(prime)
    for degree in [2, 3, 5]:
        for root in [0, 1, 2, prime // 2, prime - 1]:
            residue = pow(root, degree, prime)
            expected = sympy.nthroot_mod(residue, degree, prime, all_roots=True)
            assert root in expected
            for value in [residue, residue - prime]:
                actual = nthroot_mod(value, degree, prime, all_roots=True)
                assert actual == expected
                assert actual == sorted(set(actual))
                assert all(pow(r, degree, prime) == residue for r in actual)


@pytest.mark.parametrize("bits", [63, 64, 65])
@pytest.mark.parametrize("degree", [3, 6])
def test_hensel_lifting_across_word_boundary(bits, degree):
    modulus = 1 << bits
    # Unit inputs keep the output small, including the singular derivative
    # branch for degree six. Zero would have exponentially many roots.
    for root in [1, 3, (1 << 31) + 1]:
        residue = pow(root, degree, modulus)
        expected = sympy.nthroot_mod(residue, degree, modulus, all_roots=True)
        assert root in expected
        for value in [residue, residue - modulus]:
            actual = nthroot_mod(value, degree, modulus, all_roots=True)
            assert actual == expected
            assert actual == sorted(set(actual))
            assert all(pow(r, degree, modulus) == residue for r in actual)
