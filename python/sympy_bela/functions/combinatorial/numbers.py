"""SymPy's ``sympy.functions.combinatorial.numbers``: the number sequences
(``fibonacci``, ``bernoulli``, ``bell``, ``euler``, ...), the number-theory
functions, and the counting functions ``nC``, ``nP``, ``nT``, ``nD`` and
``stirling``.

The sequences are built-in bela functions (their ``eval``, assumptions,
rewrites and ``evalf`` are in Rust); the classes here keep SymPy's
signatures, static helpers and ``Sum`` rewrites. The counting functions keep
SymPy's argument handling and call the Rust kernels.
"""

from __future__ import annotations

import sys
from collections import defaultdict

import sympy_bela._sympy_bela as _r
import sympy_bela._sympy_bela.functions.special as _sp
from sympy_bela.concrete.summations import Sum
from sympy_bela.core import Dummy, Integer, S
from sympy_bela.core.function import DefinedFunction
from sympy_bela.core.mul import prod  # noqa: F401
from sympy_bela.functions.combinatorial._number_theory import (
    divisor_sigma,
    jacobi_symbol,
    kronecker_symbol,
    legendre_symbol,
    mobius,
    primenu,
    primeomega,
    primepi,
    reduced_totient,
    totient,
    udivisor_sigma,
)
from sympy_bela.functions.combinatorial.factorials import binomial, factorial
from sympy_bela.utilities.exceptions import sympy_deprecation_warning
from sympy_bela.utilities.misc import as_int  # noqa: F401

E = S.Exp1
I = S.ImaginaryUnit

__all__ = [
    "andre",
    "bell",
    "bernoulli",
    "carmichael",
    "catalan",
    "divisor_sigma",
    "euler",
    "fibonacci",
    "genocchi",
    "harmonic",
    "jacobi_symbol",
    "kronecker_symbol",
    "legendre_symbol",
    "lucas",
    "mobius",
    "motzkin",
    "nC",
    "nD",
    "nP",
    "nT",
    "partition",
    "primenu",
    "primeomega",
    "primepi",
    "reduced_totient",
    "stirling",
    "totient",
    "tribonacci",
    "udivisor_sigma",
]


def _deprecated(message, version, target):
    sympy_deprecation_warning(
        message,
        deprecated_since_version=version,
        active_deprecations_target=target,
        stacklevel=4,
    )


class carmichael(DefinedFunction):
    """Carmichael numbers; the static methods are deprecated wrappers of
    ``sympy.ntheory``."""

    # SymPy's class is a DefinedFunction; bela evaluates it by its eval.
    _bela_python_eval = True


def _optional(cls, args, options):
    """``cls(*args)`` without the trailing ``None`` arguments."""
    while args and args[-1] is None:
        args = args[:-1]
    return DefinedFunction.__new__(cls, *args, **options)


class catalan(DefinedFunction):
    """The Catalan numbers ``C_n``."""

    __slots__ = ()


class harmonic(DefinedFunction):
    """The harmonic numbers ``harmonic(n) = Sum(1/k, (k, 1, n))`` and
    ``harmonic(n, m) = Sum(1/k**m, (k, 1, n))``."""

    __slots__ = ()

    def __new__(cls, n, m=None, **options):
        return _sp.optional_new(cls, n, m, **options)

    def _eval_rewrite_as_Sum(self, n, m=None, **kwargs):
        return _sp.harmonic_rewrite(self, "Sum", n, m)

    def _eval_rewrite_as_polygamma(self, n, m=None, **kwargs):
        return _sp.harmonic_rewrite(self, "polygamma", n, m)

    def _eval_rewrite_as_digamma(self, n, m=1, **kwargs):
        return _sp.harmonic_rewrite(self, "digamma", n, m)

    def _eval_rewrite_as_trigamma(self, n, m=1, **kwargs):
        return _sp.harmonic_rewrite(self, "trigamma", n, m)

    def _eval_rewrite_as_zeta(self, n, m=None, **kwargs):
        return _sp.harmonic_rewrite(self, "zeta", n, m)

    def _eval_rewrite_as_tractable(self, n, m=None, limitvar=None, **kwargs):
        return _sp.harmonic_rewrite(self, "tractable", n, m)


class fibonacci(DefinedFunction):
    """The Fibonacci numbers ``F_n`` and polynomials ``F_n(x)``."""

    __slots__ = ()

    def __new__(cls, n, sym=None, **options):
        return _optional(cls, (n, sym), options)


class lucas(DefinedFunction):
    """The Lucas numbers ``L_n``."""

    __slots__ = ()


class tribonacci(DefinedFunction):
    """The Tribonacci numbers ``T_n`` and polynomials ``T_n(x)``."""

    __slots__ = ()

    def __new__(cls, n, sym=None, **options):
        return _optional(cls, (n, sym), options)


class bernoulli(DefinedFunction):
    """The Bernoulli numbers ``B_n`` (``B_1 = 1/2``), polynomials
    ``B_n(x)`` and function."""

    __slots__ = ()

    def __new__(cls, n, x=None, **options):
        return _optional(cls, (n, x), options)


class bell(DefinedFunction):
    """The Bell numbers ``B_n``, polynomials ``B_n(x)`` and incomplete
    polynomials ``B_{n,k}(x_1, ..., x_{n-k+1})``."""

    __slots__ = ()

    def __new__(cls, n, k_sym=None, symbols=None, **options):
        return _optional(cls, (n, k_sym, symbols), options)

    def _eval_rewrite_as_Sum(self, n, k_sym=None, symbols=None, **kwargs):
        if (k_sym is not None) or (symbols is not None):
            return self
        # Dobinski's formula
        if not n.is_nonnegative:
            return self
        k = Dummy("k", integer=True, nonnegative=True)
        return 1 / E * Sum(k**n / factorial(k), (k, 0, S.Infinity))


class euler(DefinedFunction):
    """The Euler numbers ``E_n``, polynomials ``E_n(x)`` and function."""

    __slots__ = ()

    def __new__(cls, n, x=None, **options):
        return _optional(cls, (n, x), options)

    def _eval_rewrite_as_Sum(self, n, x=None, **kwargs):
        if x is None and n.is_even:
            k = Dummy("k", integer=True)
            j = Dummy("j", integer=True)
            n = n / 2
            return I * Sum(
                Sum(
                    binomial(k, j)
                    * (S.NegativeOne**j * (k - 2 * j) ** (2 * n + 1))
                    / (2**k * I**k * k),
                    (j, 0, k),
                ),
                (k, 1, 2 * n + 1),
            )
        if x:
            k = Dummy("k", integer=True)
            return Sum(
                binomial(n, k) * euler(k) / 2**k * (x - S.Half) ** (n - k), (k, 0, n)
            )
        return None


class genocchi(DefinedFunction):
    """The Genocchi numbers ``G_n``, polynomials ``G_n(x)`` and function."""

    __slots__ = ()

    def __new__(cls, n, x=None, **options):
        return _optional(cls, (n, x), options)


class andre(DefinedFunction):
    """The Andre (up/down, zigzag) numbers and function."""

    __slots__ = ()


class partition(DefinedFunction):
    """The partition numbers ``p_n``."""

    __slots__ = ()
    is_integer = True
    is_nonnegative = True


class motzkin(DefinedFunction):
    """The Motzkin numbers (``motzkin(n)`` is SymPy's ``M_(n-1)``)."""

    __slots__ = ()


# -- counting -------------------------------------------------------------------


class _MultisetHistogram(tuple):
    __slots__ = ()


_N = -1
_ITEMS = -2
_M = slice(None, _ITEMS)


def _multiset_histogram(n):
    """The counts of a multiset (a dict of counts or a sequence) followed by
    the number of distinct items and the total."""
    if isinstance(n, dict):  # item: count
        if not all(isinstance(v, int) and v >= 0 for v in n.values()):
            raise ValueError
        tot = sum(n.values())
        items = sum(1 for k in n if n[k] > 0)
        return _MultisetHistogram([n[k] for k in n if n[k] > 0] + [items, tot])
    n = list(n)
    s = set(n)
    lens = len(s)
    lenn = len(n)
    if lens == lenn:
        return _MultisetHistogram([1] * lenn + [lenn, lenn])
    m = dict(zip(s, range(lens)))
    d = dict(zip(range(lens), (0,) * lens))
    for i in n:
        d[m[i]] += 1
    return _multiset_histogram(d)


def _nP(n, k=None, replacement=False):
    """``_nP`` on an int (``n`` different items) or a multiset histogram."""
    if isinstance(n, int):
        r = _r.comb_np_distinct(n, k, replacement)
        if r is None:  # not an integer in SymPy either
            return n**k if replacement else factorial(k)
        return int(r)
    r = _r.comb_np_multiset(list(n[_M]), k, replacement)
    return n[_ITEMS] ** k if r is None else int(r)


def _AOP_product(n):
    """The coefficients of ``prod(sum(x**i for i in range(nj + 1)))`` for
    ``nj`` in ``n``, as a ``defaultdict``: the number of ``r``-combinations
    of the multiset with multiplicities ``n``."""
    d = defaultdict(int)
    for i, r in enumerate(_r.comb_aop_product([int(v) for v in n])):
        d[i] = int(r)
    return d


def _eval_stirling1(n, k):
    if n == k == 0:
        return S.One
    if 0 in (n, k):
        return S.Zero
    if n == k:
        return S.One
    if k == n - 1:
        return binomial(n, 2)
    if k == n - 2:
        return (3 * n - 1) * binomial(n, 3) / 4
    if k == n - 3:
        return binomial(n, 2) * binomial(n, 4)
    return _stirling1(n, k)


def _stirling1(n, k):
    return Integer(_r.comb_stirling(n, k, True))


def _eval_stirling2(n, k):
    if n == k == 0:
        return S.One
    if 0 in (n, k):
        return S.Zero
    if n == k:
        return S.One
    if k == n - 1:
        return binomial(n, 2)
    if k == 1:
        return S.One
    if k == 2:
        return Integer(2 ** (n - 1) - 1)
    return _stirling2(n, k)


def _stirling2(n, k):
    return Integer(_r.comb_stirling(n, k, False))


def _nT(n, k):
    """The partitions of ``n`` identical items into ``k`` parts."""
    # These exact integer identities cost less than a native round trip.
    # Keep coercion/index protocols on the native path for non-exact ints.
    if type(n) is int and type(k) is int:
        if k > n or k < 0:
            return 0
        if k == n or k == 1:
            return 1
        if k == 0:
            return 0
        if k == 2:
            return n // 2
        if k == 3:
            return (n * n + 3) // 12
        d = n - k
        if d <= 3:
            return d
    return int(_r.comb_nt(n, k))


nD = _r._native_function("nD", sys.modules[__name__])

_r._register_more(
    {
        c.__name__: c
        for c in (
            catalan,
            harmonic,
            fibonacci,
            lucas,
            tribonacci,
            bernoulli,
            bell,
            euler,
            genocchi,
            andre,
            partition,
            motzkin,
        )
    }
)

import sys as _f4sys

from sympy_bela import _sympy_bela as _f4

stirling = _f4._native_function("stirling", _f4sys.modules[__name__])
_f4._native_install(carmichael, "carmichael")
del _f4, _f4sys


# Shared-table operations (scaffolded by just/native/new_op.py).
nC = _r._native_function("nC", sys.modules[__name__])
nP = _r._native_function("nP", sys.modules[__name__])
nT = _r._native_function("nT", sys.modules[__name__])
