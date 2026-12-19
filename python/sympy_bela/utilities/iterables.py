"""SymPy's ``sympy.utilities.iterables``.

The generators and sequence helpers use the shared native operation table.
Here are the pieces
that are Python by nature: the ``NotIterable`` mixin and the
``iterable``/``is_sequence`` tests that know it, ``cartes``
(``itertools.product``) and the deprecated aliases of names that moved to
the top level.
"""

import sys
from itertools import permutations  # noqa: F401 - SymPy's secondary export
from itertools import product as cartes  # noqa: F401 - SymPy's name
from operator import gt

import sympy_bela._sympy_bela as _r
from sympy_bela._sympy_bela.simplify.cse_main import numbered_symbols as _numbered_symbols
from sympy_bela.utilities.decorator import deprecated

_runs = _r._native_function("iterables.runs", sys.modules[__name__])
uniq = _r._native_function("uniq", sys.modules[__name__])
sift = _r._native_function("sift", sys.modules[__name__])
capture = _r._native_function("capture", sys.modules[__name__])
ordered_partitions = _r._native_function("ordered_partitions", sys.modules[__name__])
binary_partitions = _r._native_function("binary_partitions", sys.modules[__name__])
_set_partitions = _r._native_function("_set_partitions", sys.modules[__name__])
_partition = _r._native_function("_partition", sys.modules[__name__])
kbins = _r._native_function("kbins", sys.modules[__name__])
multiset_derangements = _r._native_function(
    "multiset_derangements", sys.modules[__name__]
)
random_derangement = _r._native_function("random_derangement", sys.modules[__name__])

is_palindromic = _r._native_function("iterables.is_palindromic", sys.modules[__name__])
flatten = _r._native_function("flatten", sys.modules[__name__])
unflatten = _r._native_function("unflatten", sys.modules[__name__])
reshape = _r._native_function("iterables.reshape", sys.modules[__name__])
group = _r._native_function("group", sys.modules[__name__])
multiset = _r._native_function("multiset", sys.modules[__name__])
take = _r._native_function("take", sys.modules[__name__])
dict_merge = _r._native_function("dict_merge", sys.modules[__name__])
common_prefix = _r._native_function("common_prefix", sys.modules[__name__])
common_suffix = _r._native_function("common_suffix", sys.modules[__name__])
prefixes = _r._native_function("prefixes", sys.modules[__name__])
postfixes = _r._native_function("postfixes", sys.modules[__name__])
has_dups = _r._native_function("has_dups", sys.modules[__name__])
has_variety = _r._native_function("has_variety", sys.modules[__name__])
rotate_left = _r._native_function("rotate_left", sys.modules[__name__])
rotate_right = _r._native_function("rotate_right", sys.modules[__name__])
least_rotation = _r._native_function("least_rotation", sys.modules[__name__])
minlex = _r._native_function("minlex", sys.modules[__name__])
rotations = _r._native_function("rotations", sys.modules[__name__])
roundrobin = _r._native_function("roundrobin", sys.modules[__name__])
iproduct = _r._native_function("iproduct", sys.modules[__name__])
filter_symbols = _r._native_function("filter_symbols", sys.modules[__name__])
ibin = _r._native_function("ibin", sys.modules[__name__])
variations = _r._native_function("variations", sys.modules[__name__])
subsets = _r._native_function("subsets", sys.modules[__name__])
multiset_permutations = _r._native_function(
    "multiset_permutations", sys.modules[__name__]
)
multiset_combinations = _r._native_function(
    "multiset_combinations", sys.modules[__name__]
)
permute_signs = _r._native_function("permute_signs", sys.modules[__name__])
signed_permutations = _r._native_function("signed_permutations", sys.modules[__name__])
generate_bell = _r._native_function("generate_bell", sys.modules[__name__])
generate_involutions = _r._native_function(
    "generate_involutions", sys.modules[__name__]
)
necklaces = _r._native_function("necklaces", sys.modules[__name__])
bracelets = _r._native_function("bracelets", sys.modules[__name__])
generate_oriented_forest = _r._native_function(
    "generate_oriented_forest", sys.modules[__name__]
)
partitions = _r._native_function("partitions", sys.modules[__name__])
multiset_partitions = _r._native_function("multiset_partitions", sys.modules[__name__])
sequence_partitions = _r._native_function("sequence_partitions", sys.modules[__name__])
sequence_partitions_empty = _r._native_function(
    "sequence_partitions_empty", sys.modules[__name__]
)
topological_sort = _r._native_function("topological_sort", sys.modules[__name__])
strongly_connected_components = _r._native_function(
    "iterables.strongly_connected_components", sys.modules[__name__]
)
connected_components = _r._native_function(
    "iterables.connected_components", sys.modules[__name__]
)
generate_derangements = _r._native_function(
    "generate_derangements", sys.modules[__name__]
)


runs = _runs


def numbered_symbols(prefix="x", cls=None, start=0, exclude=(), *args, **assumptions):
    """The symbols ``cls(f"{prefix}{i}")`` for ``i = start, start + 1, ...``
    not in ``exclude`` (Rust), from a generator as SymPy's."""
    yield from _numbered_symbols(prefix, cls, start, exclude, *args, **assumptions)


class NotIterable:
    """A mixin for classes whose instances ``iterable`` reports as not
    iterable (``list(obj)`` would never end, for example)."""


def iterable(i, exclude=(str, dict, NotIterable)):
    """Whether ``i`` can be iterated over, ``exclude`` aside; an
    ``_iterable`` attribute decides when present."""
    if hasattr(i, "_iterable"):
        return i._iterable
    try:
        iter(i)
    except TypeError:
        return False
    if exclude:
        return not isinstance(i, exclude)
    return True


def is_sequence(i, include=None):
    """Whether ``i`` is indexable and ``iterable``, or an instance of
    ``include``."""
    return (
        hasattr(i, "__getitem__")
        and iterable(i)
        or (bool(include) and isinstance(i, include))
    )


def _moved(name, target):
    return deprecated(
        f"""
    Using {name} from the sympy.utilities.iterables submodule is
    deprecated.

    Instead, use {name} from the top-level sympy namespace, like

        sympy.{name}
    """,
        deprecated_since_version="1.10",
        active_deprecations_target=target,
    )


def _compat(name):
    return deprecated(
        f"""
    Importing {name} from sympy.utilities.iterables is deprecated.
    Use from sympy import {name} instead.
    """,
        deprecated_since_version="1.10",
        active_deprecations_target="deprecated-sympy-core-compatibility",
    )


@_moved("postorder_traversal", "deprecated-traversal-functions-moved")
def postorder_traversal(node, keys=None):
    from sympy_bela.core.traversal import postorder_traversal as _postorder_traversal

    return _postorder_traversal(node, keys=keys)


@_moved("interactive_traversal", "deprecated-traversal-functions-moved")
def interactive_traversal(expr):
    from sympy_bela.interactive.traversal import (
        interactive_traversal as _interactive_traversal,
    )

    return _interactive_traversal(expr)


@_compat("default_sort_key")
def default_sort_key(*args, **kwargs):
    from sympy_bela.sympy import default_sort_key as _default_sort_key

    return _default_sort_key(*args, **kwargs)


@_compat("ordered")
def ordered(*args, **kwargs):
    from sympy_bela.sympy import ordered as _ordered

    return _ordered(*args, **kwargs)
