"""Polycyclic groups and their shared native power-commutator collector."""

import sympy_bela._sympy_bela as _r

# The shared constructor reads this live module binding (including overrides).
from sympy_bela.combinatorics.free_groups import free_group  # noqa: F401
from sympy_bela.printing.defaults import DefaultPrinting

__all__ = ["Collector", "PolycyclicGroup"]


class PolycyclicGroup(DefaultPrinting):
    """A polycyclic sequence, its series, relative orders and collector."""

    is_group = True
    is_solvable = True


class Collector(DefaultPrinting):
    """The collector of a power-commutator presentation."""


_r._native_install(PolycyclicGroup, "PolycyclicGroup")
_r._native_install(Collector, "Collector")
