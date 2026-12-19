"""SymPy's ``sympy.codegen.cxxnodes``: AST nodes specific to C++
(``using``, ``constexpr``)."""

import sympy_bela._sympy_bela.codegen as _cg
from sympy_bela.codegen.ast import Attribute, String, Token, Type, none  # noqa: F401


class using(Token):
    """Represents a 'using' statement in C++"""

    __slots__ = ()


_cg.register_classes("cxxnodes", {"using": using})

constexpr = Attribute("constexpr")
