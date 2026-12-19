"""SymPy's ``sympy.ntheory.partitions_``: the partition numbers, by the
pentagonal recurrence or the Hardy-Ramanujan-Rademacher series (in
Rust)."""

from __future__ import annotations

import sys

import sympy_bela._sympy_bela as _r

__all__ = ["npartitions"]


def _partition_rec(n: int) -> int:
    """``p(n)`` by Euler's pentagonal number recurrence."""
    return int(_r.nt_partition_rec(n))


def _partition(n: int) -> int:
    """The number of partitions of ``n``."""
    return int(_r.nt_partition(n))


npartitions = _r._native_function("npartitions", sys.modules[__name__])
