"""Expression paths: native parser and traversal, with ordinary slotted instances."""

import sys

from sympy_bela import _sympy_bela as _r
from sympy_bela.core.basic import Basic  # noqa: F401 - live source module binding


class EPath:
    r"""
    Manipulate expressions using paths.

    EPath grammar in EBNF notation::

        literal   ::= /[A-Za-z_][A-Za-z_0-9]*/
        number    ::= /-?\d+/
        type      ::= literal
        attribute ::= literal "?"
        all       ::= "*"
        slice     ::= "[" number? (":" number? (":" number?)?)? "]"
        range     ::= all | slice
        query     ::= (type | attribute) ("|" (type | attribute))*
        selector  ::= range | query range?
        path      ::= "/" selector ("/" selector)*

    See the docstring of the epath() function.

    """

    __slots__ = ("_path", "_epath")  # noqa: RUF023 - source declaration order


_r._native_install(EPath, "EPath")
epath = _r._native_function("epath", sys.modules[__name__])

__all__ = ["EPath", "epath"]
