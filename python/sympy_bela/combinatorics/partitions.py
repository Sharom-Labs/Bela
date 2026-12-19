"""Set and integer partitions (``sympy.combinatorics.partitions``).

A ``Partition`` is a ``FiniteSet`` of its blocks and an
``IntegerPartition`` a ``Basic`` over its integer and parts; the
restricted growth strings, ranks and lexicographic successors are
computed in Rust (``bela_combinatorics::partitions``).
"""

import sys

import sympy_bela._sympy_bela as _r
from sympy_bela.core import Basic, Integer, Tuple, default_sort_key, sympify
from sympy_bela.core.sympify import _sympify
from sympy_bela.ntheory._util import as_int
from sympy_bela.sets import FiniteSet, Union

_native_partitions = _r._native_function("comb_partitions", sys.modules[__name__])

__all__ = [
    "IntegerPartition",
    "Partition",
    "RGS_enum",
    "RGS_generalized",
    "RGS_rank",
    "RGS_unrank",
    "random_integer_partition",
]


class Partition(FiniteSet):
    """A partition of a set into disjoint blocks (lists, sets or
    ``FiniteSet``\\ s)."""

    _rank = None
    _partition = None

    def __new__(cls, *partition):
        args = []
        dups = False
        for arg in partition:
            if isinstance(arg, list):
                as_set = set(arg)
                if len(as_set) < len(arg):
                    dups = True
                    break
                arg = as_set
            args.append(_sympify(arg))
        if not all(isinstance(part, FiniteSet) for part in args):
            raise ValueError(
                "Each argument to Partition should be a list, set, or a FiniteSet"
            )
        U = Union(*args)
        if dups or len(U) < sum(len(arg) for arg in args):
            raise ValueError("Partition contained duplicate elements.")
        # The blocks in FiniteSet's canonical order.
        obj = Basic.__new__(cls, *FiniteSet(*args).args)
        obj.members = tuple(U)
        obj.size = len(U)
        return obj

    @property
    def partition(self):
        if self._partition is None:
            self._partition = sorted(
                [sorted(p, key=default_sort_key) for p in self.args]
            )
        return [part[:] for part in self._partition]

    def __add__(self, other):
        other = as_int(other)
        result = RGS_unrank((self.rank + other) % RGS_enum(self.size), self.size)
        return Partition.from_rgs(result, self.members)

    def __sub__(self, other):
        return self.__add__(-other)

    def __le__(self, other):
        return self.sort_key() <= sympify(other).sort_key()

    def __lt__(self, other):
        return self.sort_key() < sympify(other).sort_key()

    @property
    def inf(self):
        # SymPy's ``Min`` of the blocks: sets are not comparable.
        raise ValueError(f"The argument '{self.args[0]}' is not comparable.")

    def __gt__(self, other):
        return FiniteSet(*self.args).is_proper_superset(FiniteSet(*sympify(other).args))

    def __ge__(self, other):
        return FiniteSet(*self.args).is_superset(FiniteSet(*sympify(other).args))

    @property
    def rank(self):
        if self._rank is None:
            self._rank = RGS_rank(self.RGS)
        return self._rank

    @property
    def RGS(self):
        block = {}
        for i, part in enumerate(self.partition):
            for j in part:
                block[j] = i
        return tuple(block[i] for i in sorted(block, key=default_sort_key))

    def _sympystr(self, printer):
        items = sorted(self.args, key=default_sort_key)
        return "Partition({})".format(", ".join(printer._print(a) for a in items))


class IntegerPartition(Basic):
    """A partition of a positive integer into positive parts (largest
    first); ``IntegerPartition(8, [1, 3, 4])`` checks the sum."""

    def __new__(cls, partition, integer=None):
        from sympy_bela.containers import Dict

        if integer is not None:
            integer, partition = partition, integer
            integer = as_int(integer)
        if isinstance(partition, (dict, Dict)):
            pairs = [(as_int(k), as_int(v)) for k, v in partition.items()]
            spec = (pairs, None)
        else:
            spec = (None, [as_int(i) for i in partition])
        integer, parts = _native_partitions("integer_partition", spec, integer)
        obj = Basic.__new__(cls, Integer(integer), Tuple(*parts))
        obj.partition = list(parts)
        obj.integer = integer
        return obj

    @property
    def conjugate(self):
        return _native_partitions("conjugate", self.partition)

    def __lt__(self, other):
        return list(reversed(self.partition)) < list(reversed(other.partition))

    def __le__(self, other):
        return list(reversed(self.partition)) <= list(reversed(other.partition))

    def __str__(self):
        return str(list(self.partition))


_r._native_install(Partition, "Partition")
_r._native_install(IntegerPartition, "IntegerPartition")


random_integer_partition = _r._native_function(
    "random_integer_partition", sys.modules[__name__]
)


RGS_generalized = _r._native_function("RGS_generalized", sys.modules[__name__])


RGS_enum = _r._native_function("RGS_enum", sys.modules[__name__])


RGS_unrank = _r._native_function("RGS_unrank", sys.modules[__name__])


RGS_rank = _r._native_function("RGS_rank", sys.modules[__name__])
