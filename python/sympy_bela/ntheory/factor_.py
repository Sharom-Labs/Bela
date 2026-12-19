"""SymPy's ``sympy.ntheory.factor_``: ``factorint`` and the divisor and
number-class functions built on it. The factorization runs in Rust,
following SymPy's strategy step for step; ``factor_cache`` and the verbose
trace are kept here."""

from __future__ import annotations

import abc
import sys
from collections.abc import MutableMapping

import sympy_bela._sympy_bela as _r
from sympy_bela import _runtime

__all__ = [
    "abundance",
    "antidivisor_count",
    "antidivisors",
    "core",
    "divisor_count",
    "divisor_sigma",
    "divisors",
    "dra",
    "drm",
    "factor_cache",
    "factorint",
    "factorrat",
    "find_carmichael_numbers_in_range",
    "find_first_n_carmichaels",
    "is_abundant",
    "is_amicable",
    "is_carmichael",
    "is_deficient",
    "is_perfect",
    "mersenne_prime_exponent",
    "multiplicity",
    "multiplicity_in_factorial",
    "perfect_power",
    "pollard_pm1",
    "pollard_rho",
    "primefactors",
    "primenu",
    "primeomega",
    "proper_divisor_count",
    "proper_divisors",
    "reduced_totient",
    "smoothness",
    "smoothness_p",
    "totient",
    "udivisor_count",
    "udivisor_sigma",
    "udivisors",
]


def _core():
    import sympy_bela.sympy as c

    return c


class FactorCache(MutableMapping):
    """The largest known prime factor of integers seen by ``factorint``,
    with least-recently-used eviction beyond ``maxsize``.

    An ordinary Python object, as in SymPy; its methods are the shared
    native operations (``docs/design/general-capabilities.md``)."""

    maxsize = property(
        lambda self: _runtime.obj_property(self, _FACTOR_CACHE, "maxsize"),
        lambda self, value: _runtime.obj_property(
            self, _FACTOR_CACHE, "maxsize", value
        ),
        doc="Returns the maximum cache size; if ``None``, it is unlimited.",
    )


_FACTOR_CACHE = "sympy.ntheory.factor_.FactorCache"
_r._native_install(FactorCache, "FactorCache")
abc.update_abstractmethods(FactorCache)

factor_cache = FactorCache(maxsize=1000)


smoothness = _r._native_function("smoothness", sys.modules[__name__])


smoothness_p = _r._native_function("smoothness_p", sys.modules[__name__])


multiplicity = _r._native_function("multiplicity", sys.modules[__name__])


multiplicity_in_factorial = _r._native_function(
    "multiplicity_in_factorial", sys.modules[__name__]
)


def _perfect_power(n, next_p=2):
    """``(b, e)`` with ``b**e == n`` and ``e`` as large as possible, or
    False; ``n`` has no prime factor below ``next_p``."""
    if n <= 3:
        return False
    rv = _r.nt_perfect_power_max(n, next_p)
    return False if rv is None else (int(rv[0]), int(rv[1]))


perfect_power = _r._native_function("perfect_power", sys.modules[__name__])


pollard_rho = _r._native_function("pollard_rho", sys.modules[__name__])


pollard_pm1 = _r._native_function("pollard_pm1", sys.modules[__name__])


factorint = _r._native_function("factorint", sys.modules[__name__])


factorrat = _r._native_function("factorrat", sys.modules[__name__])


primefactors = _r._native_function("primefactors", sys.modules[__name__])


divisors = _r._native_function("divisors", sys.modules[__name__])


divisor_count = _r._native_function("divisor_count", sys.modules[__name__])


proper_divisors = _r._native_function("proper_divisors", sys.modules[__name__])


proper_divisor_count = _r._native_function(
    "proper_divisor_count", sys.modules[__name__]
)


udivisors = _r._native_function("udivisors", sys.modules[__name__])


udivisor_count = _r._native_function("udivisor_count", sys.modules[__name__])


antidivisors = _r._native_function("antidivisors", sys.modules[__name__])


antidivisor_count = _r._native_function("antidivisor_count", sys.modules[__name__])


totient = _r._native_function("totient", sys.modules[__name__])


reduced_totient = _r._native_function("reduced_totient", sys.modules[__name__])


divisor_sigma = _r._native_function("divisor_sigma", sys.modules[__name__])


def _divisor_sigma(n: int, k: int = 1) -> int:
    """The sum of the ``k``th powers of the divisors of ``n``."""
    from math import prod

    if k == 0:
        return prod(e + 1 for e in factorint(n).values())
    return prod((p ** (k * (e + 1)) - 1) // (p**k - 1) for p, e in factorint(n).items())


core = _r._native_function("core", sys.modules[__name__])


udivisor_sigma = _r._native_function("udivisor_sigma", sys.modules[__name__])


primenu = _r._native_function("primenu", sys.modules[__name__])


primeomega = _r._native_function("primeomega", sys.modules[__name__])


mersenne_prime_exponent = _r._native_function(
    "mersenne_prime_exponent", sys.modules[__name__]
)


is_perfect = _r._native_function("is_perfect", sys.modules[__name__])


abundance = _r._native_function("abundance", sys.modules[__name__])


is_abundant = _r._native_function("is_abundant", sys.modules[__name__])


is_deficient = _r._native_function("is_deficient", sys.modules[__name__])


is_amicable = _r._native_function("is_amicable", sys.modules[__name__])


is_carmichael = _r._native_function("is_carmichael", sys.modules[__name__])


find_carmichael_numbers_in_range = _r._native_function(
    "find_carmichael_numbers_in_range", sys.modules[__name__]
)


find_first_n_carmichaels = _r._native_function(
    "find_first_n_carmichaels", sys.modules[__name__]
)


dra = _r._native_function("dra", sys.modules[__name__])


drm = _r._native_function("drm", sys.modules[__name__])


# The verbose messages of SymPy's factorint.
trial_int_msg = "Trial division with ints [%i ... %i] and fail_max=%i"
trial_msg = "Trial division with primes [%i ... %i]"
rho_msg = "Pollard's rho with retries %i, max_steps %i and seed %i"
pm1_msg = "Pollard's p-1 with smoothness bound %i and seed %i"
ecm_msg = "Elliptic Curve with B1 bound %i, B2 bound %i, num_curves %i"
factor_msg = "\t%i ** %i"
fermat_msg = "Close factors satisfying Fermat condition found."
complete_msg = "Factorization is complete."
