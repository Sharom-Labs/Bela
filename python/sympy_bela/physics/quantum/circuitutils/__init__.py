"""Primitive circuit operations on quantum circuits: shells over the Rust
core (``bela_physics::quantum::gate::circuitutils``)."""

import sys as _sys
from functools import reduce
from types import GeneratorType

import sympy_bela._sympy_bela as _r
from sympy_bela.core.basic import Basic
from sympy_bela.core.containers import Tuple  # noqa: F401 -- live index-conversion class
from sympy_bela.core.mul import Mul  # noqa: F401 -- live global of the shared circuit bodies
from sympy_bela.core.sorting import default_sort_key
from sympy_bela.core.symbol import Symbol
from sympy_bela.core.sympify import sympify
from sympy_bela.physics.quantum._native import q_fn as _q_fn
from sympy_bela.physics.quantum.gate import Gate  # noqa: F401 -- live index-conversion class
from sympy_bela.utilities import numbered_symbols

__all__ = [
    "convert_to_real_indices",
    "convert_to_symbolic_indices",
    "find_subcircuit",
    "kmp_table",
    "random_insert",
    "random_reduce",
    "replace_subcircuit",
]


def _items(c):
    return c if isinstance(c, (Basic, str)) else tuple(c)


kmp_table = _r._native_function("kmp_table", _sys.modules[__name__])


def _sympify_qubit_map(mapping):
    """PRIVATE_FUNCTIONS: copy source keys and sympify each looked-up value."""
    new_map = {}
    for key in mapping:
        new_map[key] = sympify(mapping[key])
    return new_map


def convert_to_symbolic_indices(seq, start=None, gen=None, qubit_map=None):
    """Returns the circuit with symbolic indices and the dictionary mapping
    symbolic indices to real indices."""
    index_gen = numbered_symbols(prefix="i", start=-1)
    cur_ndx = next(index_gen)
    if start is not None:
        if not isinstance(start, Symbol):
            raise TypeError(f"Expected Symbol for starting index, got {start!r}.")
        cur_ndx = start
    if gen is not None:
        if not isinstance(gen, (GeneratorType, numbered_symbols().__class__)):
            raise TypeError(f"Expected a generator, got {gen!r}.")
        index_gen = gen
    if qubit_map is not None and not isinstance(qubit_map, dict):
        raise TypeError("Expected dict for existing map, got " + f"{qubit_map!r}.")
    items = list(_sympify_qubit_map(qubit_map or {}).items())
    seq = _items(seq)
    # How many fresh indices the circuit needs, then the conversion with
    # them drawn from the generator.
    n = _q_fn("circuit_leaves", seq)
    probe = [Symbol(f"_{k}") for k in range(n)]
    used = _q_fn(
        "convert_to_symbolic_indices", seq, cur_ndx, items, probe, gen is None
    )[3]
    fresh = [next(index_gen) for _ in range(used)]
    sym_seq, new_map, cur_ndx, _ = _q_fn(
        "convert_to_symbolic_indices", seq, cur_ndx, items, fresh, gen is None
    )
    return sym_seq, dict(new_map), cur_ndx, index_gen


def flatten_ids(ids):
    """The equivalent identities of the gate identities, sorted."""

    def collapse(acc, an_id):
        """PRIVATE_FUNCTIONS: append one genuine identity's sorted alternatives."""
        return acc + sorted(an_id.equivalent_ids, key=default_sort_key)

    ids = reduce(collapse, ids, [])
    ids.sort(key=default_sort_key)
    return ids


# Shared-table operations (scaffolded by just/native/new_op.py).
find_subcircuit = _r._native_function("find_subcircuit", _sys.modules[__name__])
replace_subcircuit = _r._native_function("replace_subcircuit", _sys.modules[__name__])


# Shared-table operations (scaffolded by just/native/new_op.py).
random_insert = _r._native_function("random_insert", _sys.modules[__name__])


# Shared-table operations (scaffolded by just/native/new_op.py).
random_reduce = _r._native_function("random_reduce", _sys.modules[__name__])


# Shared-table operations (scaffolded by just/native/new_op.py).
convert_to_real_indices = _r._native_function(
    "convert_to_real_indices", _sys.modules[__name__]
)
