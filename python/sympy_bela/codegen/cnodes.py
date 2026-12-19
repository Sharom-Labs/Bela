"""SymPy's ``sympy.codegen.cnodes``: AST nodes specific to the C family
of languages (``struct``, ``goto``, ``PreIncrement``, ``sizeof``, ...).
The classes are Rust (``bela_codegen``)."""

import sympy_bela._sympy_bela.codegen as _cg
from sympy_bela.codegen.ast import (  # noqa: F401
    Attribute,
    CodeBlock,
    Declaration,
    FunctionCall,
    Node,
    String,
    Token,
    Type,
    none,
)
from sympy_bela.core.basic import Basic
from sympy_bela.core.containers import Tuple  # noqa: F401
from sympy_bela.core.sympify import sympify  # noqa: F401

void = Type("void")

restrict = Attribute("restrict")  # guarantees no pointer aliasing
volatile = Attribute("volatile")
static = Attribute("static")


class CommaOperator(Basic):
    """Represents the comma operator in C"""

    __slots__ = ()

    def __new__(cls, *args):
        return _cg.codegen_new(cls, *args)


class Label(Node):
    """Label for use with e.g. goto statement."""

    __slots__ = ()


class goto(Token):
    """Represents goto in C"""

    __slots__ = ()


class PreDecrement(Basic):
    """Represents the pre-decrement operator"""

    __slots__ = ()
    nargs = 1

    def __new__(cls, *args):
        return _cg.codegen_new(cls, *args)


class PostDecrement(Basic):
    """Represents the post-decrement operator"""

    __slots__ = ()
    nargs = 1

    def __new__(cls, *args):
        return _cg.codegen_new(cls, *args)


class PreIncrement(Basic):
    """Represents the pre-increment operator"""

    __slots__ = ()
    nargs = 1

    def __new__(cls, *args):
        return _cg.codegen_new(cls, *args)


class PostIncrement(Basic):
    """Represents the post-increment operator"""

    __slots__ = ()
    nargs = 1

    def __new__(cls, *args):
        return _cg.codegen_new(cls, *args)


class struct(Node):
    """Represents a struct in C"""

    __slots__ = ()


class union(struct):
    """Represents a union in C"""

    __slots__ = ()


_cg.register_classes(
    "cnodes",
    {
        c.__name__: c
        for c in (
            CommaOperator,
            Label,
            goto,
            PreDecrement,
            PostDecrement,
            PreIncrement,
            PostIncrement,
            struct,
            union,
        )
    },
)


# Shared-table operations (scaffolded by just/native/new_op.py).
import sys as _sys

from sympy_bela import _sympy_bela as _r

sizeof = _r._native_function("sizeof", _sys.modules[__name__])
alignof = _r._native_function("alignof", _sys.modules[__name__])
