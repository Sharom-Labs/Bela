"""Brute-force checks of the group algorithms
(``sympy.combinatorics.testutil``), in Rust."""

import sys

import sympy_bela._sympy_bela as _r
from sympy_bela.combinatorics.perm_groups import PermutationGroup

_comb_testutil = _r._native_function("comb_testutil", sys.modules[__name__])

__all__ = [
    "_cmp_perm_lists",
    "_naive_list_centralizer",
    "_verify_bsgs",
    "_verify_centralizer",
    "_verify_normal_closure",
    "canonicalize_naive",
    "graph_certificate",
]


def _cmp_perm_lists(first, second):
    """Whether two lists of permutations (or array forms) hold the same
    elements."""
    return _comb_testutil("cmp_perm_lists", first, second)


def _group_arg(other, lists=True):
    if hasattr(other, "generators"):
        return other
    if lists and hasattr(other, "__getitem__"):
        return PermutationGroup(list(other))
    if hasattr(other, "array_form"):
        return PermutationGroup([other])
    return None


def _naive_list_centralizer(self, other, af=False):
    """The elements of ``self`` commuting with ``other``, by brute force."""
    # SymPy tests ``hasattr(other, 'getitem')`` here, so a list gives None.
    other = _group_arg(other, lists=False)
    if other is None:
        return None
    return _comb_testutil("naive_list_centralizer", self, other, af)


def _verify_bsgs(group, base, gens):
    """Whether ``base`` and ``gens`` form a BSGS of ``group``."""
    return _comb_testutil("verify_bsgs", group, list(base), list(gens))


def _verify_centralizer(group, arg, centr=None):
    """Whether ``centr`` (by default the computed centralizer of ``arg``)
    is the centralizer found by brute force."""
    other = _group_arg(arg, lists=False)
    if other is None:
        raise TypeError("'NoneType' object is not iterable")
    return _comb_testutil("verify_centralizer", group, other, centr)


def _verify_normal_closure(group, arg, closure=None):
    """Whether ``closure`` (by default the computed normal closure of
    ``arg``) contains the normal closure found by brute force."""
    if hasattr(arg, "generators"):
        gens = arg.generators
    elif hasattr(arg, "__getitem__"):
        gens = list(arg)
    else:
        gens = [arg]
    return _comb_testutil("verify_normal_closure", group, gens, closure)


canonicalize_naive = _r._native_function("canonicalize_naive", sys.modules[__name__])


graph_certificate = _r._native_function("graph_certificate", sys.modules[__name__])
