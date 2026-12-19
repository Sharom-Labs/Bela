"""``CRootOf`` and ``RootSum`` (``sympy.polys.rootoftools``): class shells
over the native nodes; the constructors and class methods are table
operations (``bela_native::ops::polys::rootof_class``), root isolation,
indexing and evaluation are in Rust (``bela_polytools``)."""

import sys

import sympy_bela._sympy_bela as _r
from sympy_bela.core import Expr, Rational
from sympy_bela.polys import Poly, PurePoly

__all__ = ["CRootOf", "ComplexRootOf", "RootOf", "RootSum", "rootof"]


class _pure_key_dict:
    """A dictionary keyed by univariate ``PurePoly`` (``_pure_key_dict``)."""

    def __init__(self):
        self._dict = {}

    def _key(self, k, exc):
        if not isinstance(k, PurePoly):
            if not (isinstance(k, Expr) and len(k.free_symbols) == 1):
                raise exc
            k = PurePoly(k, expand=False)
        return k

    def __getitem__(self, k):
        return self._dict[self._key(k, KeyError(k))]

    def __setitem__(self, k, v):
        self._dict[self._key(k, ValueError("expecting univariate expression"))] = v

    def __contains__(self, k):
        try:
            self[k]
            return True
        except KeyError:
            return False


class _NativeCache:
    """``_reals_cache`` and ``_complexes_cache``: membership in the native
    interval caches."""

    def __init__(self, complex_):
        self._complex = complex_

    def __contains__(self, poly):
        if not isinstance(poly, Poly):
            try:
                poly = PurePoly(poly)
            except (_r.BasePolynomialError, NotImplementedError, TypeError):
                return False
        return _r._rootof_cached(poly._rep, self._complex)


_reals_cache = _NativeCache(False)
_complexes_cache = _NativeCache(True)


def _imag_count_of_factor(f):
    """The number of imaginary roots of the irreducible ``f``."""
    return _r._rootof_imag_count(f._rep)


rootof = _r._native_function("rootof", sys.modules[__name__])


class RootOf(Expr):
    """A root of a univariate polynomial (the base of ``CRootOf``)."""

    __slots__ = ()


class ComplexRootOf(RootOf):
    """The ``index``-th root of a univariate polynomial: real roots first in
    increasing order, then complex ones by real part, then imaginary part."""

    __slots__ = ()
    is_algebraic = True
    is_complex = True
    is_finite = True

    @property
    def expr(self):
        return self.args[0]

    @property
    def index(self):
        return int(self.args[1])

    @property
    def poly(self):
        return PurePoly(self.expr, self.expr.free_symbols.pop())

    @property
    def free_symbols(self):
        return set()

    def _get_interval(self):
        return _r._crootof_interval(self)

    def _reset(self):
        _r._crootof_reset(self)

    def eval_rational(self, dx=None, dy=None, n=15):
        """A rational approximation within ``dx`` and ``dy`` of the real and
        imaginary parts, or else to ``n`` digits."""

        def tol(t):
            if not t:
                return None
            return t if isinstance(t, Rational) else Rational(str(t))

        return _r._crootof_eval_rational(self, tol(dx), tol(dy), int(n))


CRootOf = ComplexRootOf


class RootSum(Expr):
    """``RootSum(expr, func)``: ``func`` summed over the roots of the
    polynomial ``expr``."""

    __slots__ = ()

    @property
    def expr(self):
        return self.args[0]

    @property
    def fun(self):
        return self.args[1]

    @property
    def poly(self):
        return PurePoly(self.args[0], self.args[2])


_r._register_more({"ComplexRootOf": ComplexRootOf, "RootSum": RootSum})
_r._native_install(RootOf, "RootOf")
_r._native_install(ComplexRootOf, "ComplexRootOf")
_r._native_install(RootSum, "RootSum")
