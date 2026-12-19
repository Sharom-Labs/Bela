"""SymPy's ``AlgebraicField`` (``sympy.polys.domains.algebraicfield``)."""

from sympy_bela._sympy_bela.polys.domains import ANP
from sympy_bela.polys.domains.characteristiczero import CharacteristicZero
from sympy_bela.polys.domains.field import Field
from sympy_bela.polys.domains.simpledomain import SimpleDomain

__all__ = ["AlgebraicField"]

# The maximal order, discriminant and nilradicals of each field, computed once.
_orders = {}


def _round_two(K):
    if K not in _orders:
        from sympy_bela.polys.numberfields.basis import round_two

        radicals = {}
        ZK, dK = round_two(K, radicals=radicals)
        _orders[K] = (ZK, dK, radicals)
    return _orders[K]


class AlgebraicField(Field, CharacteristicZero, SimpleDomain):
    """A number field ``QQ<a>``: ``AlgebraicField(QQ, *ext, alias=None)``."""

    __slots__ = ()
    _kind = "Alg"
    dtype = ANP

    def galois_group(self, by_name=False, max_tries=30, randomize=False):
        """The Galois group of the Galois closure of the field."""
        return self.ext.minpoly_of_element().galois_group(
            by_name=by_name, max_tries=max_tries, randomize=randomize
        )

    def maximal_order(self):
        """The ring of integers, a ``Submodule`` of the power basis."""
        return _round_two(self)[0]

    def discriminant(self):
        """The discriminant of the field."""
        return _round_two(self)[1]

    def integral_basis(self, fmt=None):
        """The integral basis, as elements (``fmt=None``), expressions
        (``'sympy'``) or ``AlgebraicNumber``s (``'alg'``)."""
        M = self.maximal_order().QQ_matrix
        B = [self.new(list(reversed(M[:, j].flat()))) for j in range(M.shape[1])]
        if fmt == "sympy":
            return [self.to_sympy(b) for b in B]
        if fmt == "alg":
            return [self.to_alg_num(b) for b in B]
        return B

    def primes_above(self, p):
        """The prime ideals over the rational prime ``p``."""
        from sympy_bela.polys.numberfields.primes import prime_decomp

        ZK, dK, radicals = _round_two(self)
        return prime_decomp(p, ZK=ZK, dK=dK, radical=radicals.get(p))


# Shared-table operations (scaffolded by just/native/new_op.py).
from sympy_bela import _sympy_bela as _r

_r._native_install(AlgebraicField, "AlgebraicField")
