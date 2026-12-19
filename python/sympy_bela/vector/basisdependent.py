"""``BasisDependent``, what vectors and dyadics share, and the classes of
their sums, products and zeros. The arithmetic and the methods are in
Rust; the scalar operations a user may customize (``diff``, ``evalf``,
``factor``, ``trigsimp``) are applied to each component."""

from sympy_bela._sympy_bela.polys.polytools import factor
from sympy_bela._sympy_bela.simplify import trigsimp as _trigsimp
from sympy_bela.core import Add, Expr, Mul, diff
from sympy_bela.simplify.simplify import simplify as simp  # noqa: F401 - native scalar binding

from ._glue import _r, bind, new

# Source-level scalar bindings used by the shared component-map operations.
fctr = factor
tsimp = _trigsimp
df = diff

__all__ = [
    "BasisDependent",
    "BasisDependentAdd",
    "BasisDependentMul",
    "BasisDependentZero",
]


class BasisDependent(Expr):
    """The base class of ``Vector`` and ``Dyadic``."""

    __slots__ = ()

    def __new__(cls, *args):
        return new(cls, *args)

    def evalf(
        self,
        n=15,
        subs=None,
        maxn=100,
        chop=False,
        strict=False,
        quad=None,
        verbose=False,
    ):
        o = {
            "subs": subs,
            "maxn": maxn,
            "chop": chop,
            "strict": strict,
            "quad": quad,
            "verbose": verbose,
        }
        return _r._vec("map", self, lambda v: v.evalf(n, **o))

    n = evalf

    def _eval_trigsimp(self, **opts):
        return _r._vec("map", self, lambda v: _trigsimp(v, **opts))

    trigsimp = _eval_trigsimp

    def _eval_Integral(self, *symbols, **assumptions):
        from sympy_bela.integrals import Integral

        return _r._vec("map", self, lambda v: Integral(v, *symbols, **assumptions))


bind(BasisDependent, props="components _sys")
_r._native_install(BasisDependent, "BasisDependent")
BasisDependent.n = BasisDependent.evalf


class BasisDependentAdd(BasisDependent, Add):
    """A sum of vectors or dyadics."""

    __slots__ = ()
    __new__ = new


class BasisDependentMul(BasisDependent, Mul):
    """A scalar times a base vector or dyadic."""

    __slots__ = ()
    __new__ = new


class BasisDependentZero(BasisDependent):
    """The zero vector or dyadic."""

    __slots__ = ()

    def __new__(cls):
        return new(cls)


for _cls in (BasisDependentAdd, BasisDependentMul):
    bind(_cls, props="precedence _base_instance _measure_number")
_r._native_install(BasisDependentZero, "BasisDependentZero")
