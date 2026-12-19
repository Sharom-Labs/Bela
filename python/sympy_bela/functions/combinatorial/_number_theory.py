"""The number-theory ``Function`` classes of SymPy's
``sympy.functions.combinatorial.numbers`` (``totient``, ``mobius``,
``primepi``, ...). They are built-in bela functions: their ``eval`` and
assumptions are in Rust (``build/numbers/ntfunc``). ``totient`` and
``reduced_totient`` also take a factorization ``{p: e}``, as SymPy's do.
"""

from __future__ import annotations

import sys as _sys

import sympy_bela._sympy_bela as _r

_totient_factors = _r._native_function(
    "_slim_lv1_nt_totient_factors", _sys.modules[__name__]
)
from sympy_bela.core import Integer
from sympy_bela.core.function import DefinedFunction
from sympy_bela.ntheory._util import as_int


def _dict_arg(n):
    """A factorization ``{p: e}`` given in place of ``n`` (SymPy's
    ``Dict``), as integer pairs; None for anything else."""
    if isinstance(n, dict):
        return [(as_int(p), as_int(e)) for p, e in n.items()]
    return None


class totient(DefinedFunction):
    """Euler's totient function."""

    is_integer = True
    is_positive = True

    def __new__(cls, n, **options):
        fac = _dict_arg(n)
        if fac is not None:
            return Integer(_totient_factors(fac, False))
        return DefinedFunction.__new__(cls, n, **options)


class reduced_totient(DefinedFunction):
    """Carmichael's reduced totient function."""

    is_integer = True
    is_positive = True

    def __new__(cls, n, **options):
        fac = _dict_arg(n)
        if fac is not None:
            return Integer(_totient_factors(fac, True))
        return DefinedFunction.__new__(cls, n, **options)


class mobius(DefinedFunction):
    """The Mobius function."""

    is_integer = True
    is_prime = False


class primenu(DefinedFunction):
    """The number of distinct prime factors."""

    is_integer = True
    is_nonnegative = True


class primeomega(DefinedFunction):
    """The number of prime factors counted with multiplicity."""

    is_integer = True
    is_nonnegative = True


class primepi(DefinedFunction):
    """The prime counting function."""

    is_integer = True
    is_nonnegative = True


class divisor_sigma(DefinedFunction):
    """The sum of the ``k``th powers of the divisors."""

    is_integer = True
    is_positive = True


class legendre_symbol(DefinedFunction):
    """The Legendre symbol ``(a / p)``."""

    is_integer = True
    is_prime = False


class jacobi_symbol(DefinedFunction):
    """The Jacobi symbol ``(m / n)``."""

    is_integer = True
    is_prime = False


class udivisor_sigma(DefinedFunction):
    """The sum of the ``k``th powers of the unitary divisors."""

    is_integer = True
    is_positive = True


class kronecker_symbol(DefinedFunction):
    """The Kronecker symbol ``(a / n)``."""

    is_integer = True
    is_prime = False


_r._register_more(
    {
        c.__name__: c
        for c in (
            totient,
            reduced_totient,
            mobius,
            primenu,
            primeomega,
            primepi,
            divisor_sigma,
            udivisor_sigma,
            legendre_symbol,
            jacobi_symbol,
            kronecker_symbol,
        )
    }
)
