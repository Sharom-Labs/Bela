"""``sympy.assumptions.sathandlers``: the facts ``satask`` knows about the
classes of expressions. The built-in facts are in Rust
(``bela_assumptions::sathandlers``); ``ClassFactRegistry`` holds
facts that user code registers.
"""

from __future__ import annotations

from collections import defaultdict  # noqa: F401 (ClassFactRegistry's live `defaultdict`)

import sympy_bela._sympy_bela as _r

__all__ = [
    "ClassFactRegistry",
    "allargs",
    "anyarg",
    "class_fact_registry",
    "exactlyonearg",
]


allargs = _r._native_function("allargs", __import__("sys").modules[__name__])
anyarg = _r._native_function("anyarg", __import__("sys").modules[__name__])
exactlyonearg = _r._native_function(
    "exactlyonearg", __import__("sys").modules[__name__]
)


class ClassFactRegistry:
    """A registry of facts about classes of expressions: ``register`` adds
    a function returning one fact, ``multiregister`` one returning several;
    calling the registry with an expression gives the facts of its class
    and superclasses.

    >>> from sympy_bela.sympy import Q, Mul
    >>> from sympy_bela.assumptions.sathandlers import ClassFactRegistry
    >>> fact_registry = ClassFactRegistry()
    >>> @fact_registry.multiregister(Mul)
    ... def _(expr):
    ...     return [Q.integer(expr)]
    """

    def __getitem__(self, key):
        ret1 = self.singlefacts[key]
        for k in self.singlefacts:
            if issubclass(key, k):
                ret1 |= self.singlefacts[k]
        ret2 = self.multifacts[key]
        for k in self.multifacts:
            if issubclass(key, k):
                ret2 |= self.multifacts[k]
        return ret1, ret2

    def __call__(self, expr):
        ret = set()
        handlers1, handlers2 = self[type(expr)]
        ret.update(h(expr) for h in handlers1)
        for h in handlers2:
            ret.update(h(expr))
        return ret


# Object model (`defaultdict` layout, contract A7.8): `__init__`,
# `register` and `multiregister` are table operations.
_r._native_install(ClassFactRegistry, "ClassFactRegistry")


class _BuiltinFacts(ClassFactRegistry):
    """The registry of bela's built-in class facts (computed in Rust)."""

    def __call__(self, expr):
        return set(_r._class_facts(expr)) | super().__call__(expr)


class_fact_registry = _BuiltinFacts()


from sympy_bela.core.symbol import Symbol as _Symbol

x = _Symbol("x")
