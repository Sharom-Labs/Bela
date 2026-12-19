"""SymPy's ``sympy.printing.tree``: an expression tree as text. The
functions are Rust (``crates/bela-py/src/printing/tree.rs``)."""

import sys as _sys

import sympy_bela._sympy_bela as _r

_tree_print_node = _r._native_function("slim_pr3_tree_node", _sys.modules[__name__])
_tree = _r._native_function("slim_pr3_tree", _sys.modules[__name__])


def print_node(node, assumptions=True):
    """Returns information about the "node": its class name, string
    representation and assumptions."""
    return _tree_print_node(node, assumptions)


def tree(node, assumptions=True):
    """Returns a tree representation of "node" as a string."""
    return _tree(node, assumptions)


def print_tree(node, assumptions=True):
    """Prints a tree representation of "node"."""
    print(tree(node, assumptions=assumptions))


# Shared-table operations (scaffolded by just/native/new_op.py).
pprint_nodes = _r._native_function("pprint_nodes", _sys.modules[__name__])
