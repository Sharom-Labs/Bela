"""Utilities on bases and strong generating sets
(``sympy.combinatorics.util``), in Rust."""

import sys

import sympy_bela._sympy_bela as _r
import sympy_bela.combinatorics.perm_groups  # noqa: F401  (registers the classes)

_comb_util = _r._native_function("comb_util", sys.modules[__name__])

__all__ = [
    "_base_ordering",
    "_check_cycles_alt_sym",
    "_distribute_gens_by_base",
    "_handle_precomputed_bsgs",
    "_orbits_transversals_from_bsgs",
    "_remove_gens",
    "_strip",
    "_strong_gens_from_distr",
]


def _base_ordering(base, degree):
    """The position of each point when the base points come first."""
    return _comb_util("base_ordering", list(base), degree)


def _check_cycles_alt_sym(perm):
    """Whether ``perm`` has a cycle of prime length p with n/2 < p < n-2."""
    return _comb_util("check_cycles_alt_sym", perm)


def _distribute_gens_by_base(base, gens):
    """The generators of each basic stabilizer."""
    return _comb_util("distribute_gens_by_base", list(base), list(gens))


def _handle_precomputed_bsgs(
    base, strong_gens, transversals=None, basic_orbits=None, strong_gens_distr=None
):
    """``(transversals, basic_orbits, strong_gens_distr)``, computing the
    ones not given."""
    return _comb_util(
        "handle_precomputed_bsgs",
        list(base),
        list(strong_gens),
        transversals,
        basic_orbits,
        strong_gens_distr,
    )


def _orbits_transversals_from_bsgs(
    base, strong_gens_distr, transversals_only=False, slp=False
):
    """The basic orbits and transversals of a BSGS."""
    return _comb_util(
        "orbits_transversals_from_bsgs",
        list(base),
        list(strong_gens_distr),
        transversals_only,
        slp,
    )


def _remove_gens(base, strong_gens, basic_orbits=None, strong_gens_distr=None):
    """The strong generators without those the basic orbits don't need."""
    return _comb_util(
        "remove_gens", list(base), list(strong_gens), basic_orbits, strong_gens_distr
    )


def _strip(g, base, orbits, transversals):
    """Sift ``g`` through the stabilizer chain: ``(residue, level)``."""
    return _comb_util("strip", g, list(base), orbits, list(transversals))


def _strong_gens_from_distr(strong_gens_distr):
    """The strong generators of a distribution over the basic stabilizers."""
    return _comb_util("strong_gens_from_distr", list(strong_gens_distr))
