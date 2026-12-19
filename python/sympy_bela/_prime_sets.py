"""Python classes for the native prime set and its lazy finite intervals."""

import sys

import sympy_bela._sympy_bela as _r
from sympy_bela.sets import Set

_module = sys.modules[__name__]
primes = _r._native_function("primes", _module)
_primes_set = _r._native_function("primes_set", _module)


class PrimesType(Set):
    """The infinite set of primes, exported as ``Primes``."""

    __slots__ = ()
    is_iterable = True
    is_empty = False
    is_finite_set = False

    def __new__(cls):
        return _primes_set()

    def __reduce__(self):
        return (PrimesType, ())


class PrimeSequence(Set):
    """A re-iterable, indexable prime interval."""

    __slots__ = ()
    is_iterable = True
    is_finite_set = True

    def __new__(cls, *args, **kwargs):
        return primes(*args, **kwargs)

    def __reduce__(self):
        return (PrimeSequence, self.args)


_r._register_more({"PrimesType": PrimesType, "PrimeSequence": PrimeSequence})
_r._native_install(PrimesType, "PrimesType")
_r._native_install(PrimeSequence, "PrimeSequence")
Primes = _primes_set()
