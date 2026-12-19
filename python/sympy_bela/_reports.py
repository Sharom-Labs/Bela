"""Sequence protocols for the engine's indexable report views."""

from collections.abc import Sequence
from operator import index


class ReportSequence(Sequence):
    """Read step or rewrite objects by index without converting other records."""

    __slots__ = ("_native",)

    def __init__(self, native):
        self._native = native

    def __len__(self):
        return len(self._native)

    def __getitem__(self, key):
        if isinstance(key, slice):
            return tuple(self._native[i] for i in range(*key.indices(len(self))))
        i = index(key)
        if i < -len(self) or i >= len(self):
            raise IndexError("report index out of range")
        return self._native[i]
