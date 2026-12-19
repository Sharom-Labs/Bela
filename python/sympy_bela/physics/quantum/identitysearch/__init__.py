"""Searching for gate identities: shells over the Rust core
(``bela_physics::quantum::gate::identitysearch``)."""

from collections import deque  # noqa: F401 -- live constructor of bfs_identity_search

import sympy_bela._sympy_bela as _r
from sympy_bela import _physics_native as _qn
from sympy_bela._random import randint  # noqa: F401 - live source draw binding
from sympy_bela.core.basic import Basic
from sympy_bela.core.mul import Mul
from sympy_bela.core.numbers import Number, equal_valued  # noqa: F401 - live bindings
from sympy_bela.physics.quantum._native import q_fn as _q_fn
from sympy_bela.physics.quantum.qexpr import _Registered
from sympy_bela.physics.quantum.represent import represent  # noqa: F401 - live binding

__all__ = [
    "GateIdentity",
    "bfs_identity_search",
    "generate_equivalent_ids",
    "generate_gate_rules",
    "is_degenerate",
    "is_reducible",
    "is_scalar_nonsparse_matrix",
    "is_scalar_sparse_matrix",
    "random_identity_search",
]


def _seq(circuit):
    return circuit if isinstance(circuit, Basic) else tuple(circuit)


def is_scalar_sparse_matrix(circuit, nqubits, identity_only, eps=1e-11):
    """Checks if a given scipy.sparse matrix is a scalar matrix."""
    return is_scalar_nonsparse_matrix(circuit, nqubits, identity_only, eps)


def _op(left, right, right_side, last):
    return _q_fn("gate_rule_op", tuple(left), tuple(right), right_side, last)


def ll_op(left, right):
    """Perform a LL operation."""
    return _op(left, right, False, False)


def lr_op(left, right):
    """Perform a LR operation."""
    return _op(left, right, False, True)


def rl_op(left, right):
    """Perform a RL operation."""
    return _op(left, right, True, False)


def rr_op(left, right):
    """Perform a RR operation."""
    return _op(left, right, True, True)


def generate_gate_rules(gate_seq, return_as_muls=False):
    """Returns a set of gate rules."""
    return _q_fn("generate_gate_rules", _seq(gate_seq), return_as_muls)


def generate_equivalent_ids(gate_seq, return_as_muls=False):
    """Returns a set of equivalent gate identities."""
    return _q_fn("generate_equivalent_ids", _seq(gate_seq), return_as_muls)


class GateIdentity(_Registered, Basic):
    """Wrapper class for circuits that reduce to a scalar value."""

    _q_role = "GateIdentity"

    def __new__(cls, *args):
        return _qn.q_raw(cls, args)

    @property
    def circuit(self):
        return Mul(*self.args)

    @property
    def gate_rules(self):
        return generate_gate_rules(self.args)

    @property
    def equivalent_ids(self):
        return generate_equivalent_ids(self.args)

    @property
    def sequence(self):
        return self.args

    def __str__(self):
        """Returns the string of gates in a tuple."""
        return str(self.circuit)


_r._q_register(GateIdentity)


# Shared-table operations (scaffolded by just/native/new_op.py).
import sys as _sys

is_degenerate = _r._native_function("is_degenerate", _sys.modules[__name__])


# Shared-table operations (scaffolded by just/native/new_op.py).
is_reducible = _r._native_function("is_reducible", _sys.modules[__name__])


# Shared-table operations (scaffolded by just/native/new_op.py).
random_identity_search = _r._native_function(
    "random_identity_search", _sys.modules[__name__]
)


# Shared-table operations (scaffolded by just/native/new_op.py).
is_scalar_nonsparse_matrix = _r._native_function(
    "is_scalar_nonsparse_matrix", _sys.modules[__name__]
)

is_scalar_matrix = is_scalar_nonsparse_matrix


# Shared-table operations (scaffolded by just/native/new_op.py).
bfs_identity_search = _r._native_function("bfs_identity_search", _sys.modules[__name__])
