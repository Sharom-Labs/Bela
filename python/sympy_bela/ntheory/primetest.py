"""SymPy's ``sympy.ntheory.primetest``: primality and pseudoprime tests
(the tests run in Rust)."""

from __future__ import annotations

import sys

import sympy_bela._sympy_bela as _r

__all__ = [
    "MERSENNE_PRIME_EXPONENTS",
    "is_euler_jacobi_pseudoprime",
    "is_euler_pseudoprime",
    "is_extra_strong_lucas_prp",
    "is_fermat_pseudoprime",
    "is_gaussian_prime",
    "is_lucas_prp",
    "is_mersenne_prime",
    "is_square",
    "is_strong_lucas_prp",
    "isprime",
    "mr",
    "proth_test",
]

MERSENNE_PRIME_EXPONENTS = tuple(_r.nt_mersenne_exponents())


is_fermat_pseudoprime = _r._native_function(
    "is_fermat_pseudoprime", sys.modules[__name__]
)


is_euler_pseudoprime = _r._native_function(
    "is_euler_pseudoprime", sys.modules[__name__]
)


is_euler_jacobi_pseudoprime = _r._native_function(
    "is_euler_jacobi_pseudoprime", sys.modules[__name__]
)


is_square = _r._native_function("is_square", sys.modules[__name__])


mr = _r._native_function("mr", sys.modules[__name__])


def _lucas_extrastrong_params(n):
    """``(D, P, Q)`` for the extra strong Lucas test, or ``(0, 0, 0)``."""
    return tuple(int(v) for v in _r.nt_lucas_extrastrong_params(n))


def _lucas_sequence(n, P, Q, k):
    """``(U_k mod n, V_k mod n, Q**k mod n)``."""
    return tuple(int(v) for v in _r.nt_lucas_sequence(n, P, Q, k))


is_lucas_prp = _r._native_function("is_lucas_prp", sys.modules[__name__])


is_strong_lucas_prp = _r._native_function("is_strong_lucas_prp", sys.modules[__name__])


is_extra_strong_lucas_prp = _r._native_function(
    "is_extra_strong_lucas_prp", sys.modules[__name__]
)


proth_test = _r._native_function("proth_test", sys.modules[__name__])


def _lucas_lehmer_primality_test(p):
    """Whether ``2**p - 1`` is prime, for an odd prime ``p``."""
    return _r.nt_lucas_lehmer(p)


is_mersenne_prime = _r._native_function("is_mersenne_prime", sys.modules[__name__])


isprime = _r._native_function("isprime", sys.modules[__name__])


is_gaussian_prime = _r._native_function("is_gaussian_prime", sys.modules[__name__])
