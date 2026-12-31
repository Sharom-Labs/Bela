"""SymPy's ``Dict`` (``sympy.core.containers.Dict``): an immutable
dictionary as a ``Basic``.

Its arguments are the ``Tuple(key, value)`` pairs in SymPy's ``ordered``
order, so two Dicts with the same items are the same node.
"""

from __future__ import annotations

from sympy_bela import _sympy_bela as _r
from sympy_bela.core import Basic, SympifyError, default_sort_key
from sympy_bela.core.sympify import _sympify

__all__ = ["Dict"]


class Dict(Basic):
    """``Dict({k: v, ...})`` or ``Dict((k, v), ...)``: an immutable
    dictionary of expressions."""

    # What is known of it follows from its arguments. So the answers about an
    # expression with a sparse matrix are kept, rather than asked for again
    # at every level above it.
    __bela_pure__ = True

    @property
    def elements(self):
        return frozenset(self.args)

    @property
    def _dict(self):
        items = getattr(self, "_items", None)
        if items is None:
            # Rebuilt from the arguments (by subs, say).
            items = dict(self.args)
        return items

    def __getitem__(self, key):
        try:
            key = _sympify(key)
        except SympifyError:
            raise KeyError(key) from None
        return self._dict[key]

    def __setitem__(self, key, value):
        raise NotImplementedError("SymPy Dicts are Immutable")

    def __iter__(self):
        return iter(self._dict)

    def __len__(self):
        return len(self.args)

    def __contains__(self, key):
        try:
            key = _sympify(key)
        except SympifyError:
            return False
        return key in self._dict

    def __lt__(self, other):
        return _sympify(self.args < other.args)

    @property
    def _sorted_args(self):
        return tuple(sorted(self.args, key=default_sort_key))

    def __eq__(self, other):
        if isinstance(other, dict):
            return self == Dict(other)
        return super().__eq__(other)

    def __ne__(self, other):
        return not self == other

    __hash__ = Basic.__hash__

    def _sympystr(self, printer):
        return printer._print_Dict(self)


_r._native_install(Dict, "Dict")
