"""SymPy's ``sympy.ntheory.generate``: the prime ``Sieve``, stepping
between primes and counting and indexing primes and composites. The
sieving and counting run in Rust."""

from __future__ import annotations

import sys

import sympy_bela._sympy_bela as _r

__all__ = [
    "Sieve",
    "composite",
    "compositepi",
    "cycle_length",
    "nextprime",
    "prevprime",
    "prime",
    "primepi",
    "primerange",
    "primorial",
    "randprime",
    "sieve",
]


# SymPy's `Sieve` over the shared sieve value: the methods and protocols
# are the table's operations (`bela_native::ops::ntheory::sieve`).
Sieve = _r.Sieve
_r._native_install(Sieve, "Sieve")

# The global sieve, shared with the engine (and C's
# `bela_val_sieve_global`): `primerange` and `prime` grow it as SymPy's.
sieve = _r._global_sieve()


prime = _r._native_function("prime", sys.modules[__name__])


primepi = _r._native_function("primepi", sys.modules[__name__])


def _primepi(n: int) -> int:
    """The number of primes ``<= n``."""
    if n < 2:
        return 0
    return int(_r.nt_primepi(int(n)))


nextprime = _r._native_function("nextprime", sys.modules[__name__])


prevprime = _r._native_function("prevprime", sys.modules[__name__])


primerange = _r._native_function("primerange", sys.modules[__name__])


randprime = _r._native_function("randprime", sys.modules[__name__])


primorial = _r._native_function("primorial", sys.modules[__name__])


cycle_length = _r._native_function("cycle_length", sys.modules[__name__])


composite = _r._native_function("composite", sys.modules[__name__])


compositepi = _r._native_function("compositepi", sys.modules[__name__])
