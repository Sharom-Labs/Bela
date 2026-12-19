"""Rewriting systems of finitely presented groups
(``sympy.combinatorics.rewritingsystem``), in Rust
(``bela_combinatorics::rewriting``)."""

import sys
from collections.abc import MutableMapping

import sympy_bela._sympy_bela as _r

_rw_new = _r._native_function("rw_new", sys.modules[__name__])
_rw_op = _r._native_function("rw", sys.modules[__name__])

_rule_set = _r._native_function("_rewriting_rule_set", sys.modules[__name__])
_rule_remove = _r._native_function("_rewriting_rule_remove", sys.modules[__name__])


class _RulesView(MutableMapping):
    """Live runtime view of the engine's typed free-word rule fields."""

    def __init__(self, owner):
        self.owner = owner

    def _snapshot(self):
        owner = self.owner
        return {owner._e(k): owner._e(v) for k, v in _rw_op(owner._st, "rules")}

    def __getitem__(self, key):
        return self._snapshot()[key]

    def __iter__(self):
        return iter(self._snapshot())

    def __len__(self):
        return len(_rw_op(self.owner._st, "rules"))

    def __setitem__(self, key, value):
        owner = self.owner
        _rule_set(owner, owner._w(key), owner._w(value))

    def __delitem__(self, key):
        self._snapshot()[key]  # preserve the ordinary missing-key exception
        _rule_remove(self.owner, self.owner._w(key))

    def __repr__(self):
        return repr(self._snapshot())

    def copy(self):
        return self._snapshot()


__all__ = ["RewritingSystem"]


class RewritingSystem:
    """The rules ``lhs -> rhs`` of a group's relators, with reduction,
    Knuth-Bendix completion and a reduction automaton."""

    def __init__(self, group):
        self.group = group
        self.alphabet = group.generators
        self._free = group.free_group
        self._st = _rw_new(
            len(self._free.generators), [self._free._word(r) for r in group.relators]
        )
        self._rules_view = _RulesView(self)

    def _w(self, w):
        return self._free._word(w)

    def _e(self, w):
        return self._free._elem(w)

    def set_max(self, n):
        _rw_op(self._st, "set_max", n)

    @property
    def maxeqns(self):
        return _rw_op(self._st, "maxeqns")

    @property
    def is_confluent(self):
        return _rw_op(self._st, "is_confluent")

    @property
    def _is_confluent(self):
        return _rw_op(self._st, "_is_confluent")

    @property
    def rules(self):
        return self._rules_view

    def add_rule(self, w1, w2, check=False):
        keys = _rw_op(self._st, "add_rule", self._w(w1), self._w(w2), check)
        return {self._e(k) for k in keys}

    def reduce(self, word, exclude=None):
        ex = None if exclude is None else self._w(exclude)
        return self._e(_rw_op(self._st, "reduce", self._w(word), ex))

    def reduce_using_automaton(self, word):
        return self._e(_rw_op(self._st, "reduce_using_automaton", self._w(word)))


_r._native_install(RewritingSystem, "RewritingSystem")
