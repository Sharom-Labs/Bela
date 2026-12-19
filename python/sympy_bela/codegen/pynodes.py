"""SymPy's ``sympy.codegen.pynodes``: AST nodes specific to Python
(``List``, ``NumExprEvaluate``)."""

import sympy_bela._sympy_bela.codegen as _cg
from sympy_bela.codegen.abstract_nodes import List as AbstractList
from sympy_bela.codegen.ast import Token


class List(AbstractList):
    __slots__ = ()


class NumExprEvaluate(Token):
    """represents a call to :class:`numexpr`s :func:`evaluate`"""

    __slots__ = ()


_cg.register_classes("pynodes", {"List": List, "NumExprEvaluate": NumExprEvaluate})
