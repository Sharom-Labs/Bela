"""SymPy's ``Str`` (``sympy.core.symbol.Str``): an atom holding a string.

SymPy uses it for names in the arguments of objects that are not
mathematical scalars (a morphism's or a category's name), where a
``Symbol`` would wrongly be a free symbol. It is a native node
(``Node::Str`` in ``bela_core``): equal by name, ordered as SymPy's
``Atom``, printing as its name, and as ``Str('name')`` by ``srepr``.
"""

from __future__ import annotations

import sympy_bela._sympy_bela as _r
from sympy_bela.core import Atom

__all__ = ["Str"]


class Str(Atom):
    """A string as an atom: ``Str("f").name == "f"``."""

    __slots__ = ()

    def __new__(cls, name, **kwargs):
        if not isinstance(name, str):
            raise TypeError(f"name should be a string, not {type(name)!r}")
        return _r._str_atom(name)

    name = _r.Base._name

    def __getnewargs__(self):
        return (self.name,)

    def __reduce__(self):
        return (Str, (self.name,))

    def _hashable_content(self):
        return (self.name,)


_r._register_more({"Str": Str})
