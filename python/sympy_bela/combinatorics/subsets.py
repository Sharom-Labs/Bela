"""Subsets of a finite superset (``sympy.combinatorics.subsets``).

The orderings and ranks are computed in Rust
(``bela_combinatorics::subsets``) on the positions of the subset's
elements in the superset.
"""

import sys
from itertools import combinations  # noqa: F401 - live binding used by native ksubsets

import sympy_bela._sympy_bela as _r

_comb_subset = _r._native_function("comb_subset", sys.modules[__name__])

__all__ = ["Subset", "ksubsets"]


class Subset:
    """A subset of a superset (both sequences), in the subset's order."""

    _rank_binary = None
    _rank_lex = None
    _rank_graycode = None
    _subset = None
    _superset = None

    def __new__(cls, subset, superset):
        if len(subset) > len(superset):
            raise ValueError(
                "Invalid arguments have been provided. The "
                "superset must be larger than the subset."
            )
        for elem in subset:
            if elem not in superset:
                raise ValueError(
                    "The superset provided is invalid as it does "
                    f"not contain the element {elem}"
                )
        obj = object.__new__(cls)
        obj._subset = subset
        obj._superset = superset
        return obj

    def __eq__(self, other):
        if not isinstance(other, Subset):
            return NotImplemented
        return self.subset == other.subset and self.superset == other.superset

    def _q(self, op, k=None):
        return _comb_subset(op, self.subset, self.superset, k)

    @property
    def rank_binary(self):
        if self._rank_binary is None:
            self._rank_binary = self._q("rank_binary")
        return self._rank_binary

    @property
    def rank_lexicographic(self):
        if self._rank_lex is None:
            self._rank_lex = self._q("rank_lexicographic")
        return self._rank_lex

    @property
    def rank_gray(self):
        if self._rank_graycode is None:
            self._rank_graycode = self._q("rank_gray")
        return self._rank_graycode

    @property
    def subset(self):
        return self._subset[:]

    @property
    def size(self):
        return len(self.subset)

    @property
    def superset(self):
        return self._superset[:]

    @property
    def superset_size(self):
        return len(self.superset)

    @property
    def cardinality(self):
        return 2 ** (self.superset_size)


_r._native_install(Subset, "Subset")


# Shared-table operations (scaffolded by just/native/new_op.py).
import sys as _sys

ksubsets = _r._native_function("ksubsets", _sys.modules[__name__])
