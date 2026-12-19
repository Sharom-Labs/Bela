"""SymPy's ``sympy.codegen.ast``: the nodes of the code AST
(``Assignment``, ``CodeBlock``, ``For``, ``Variable``, ``FunctionDefinition``,
the types ``Type``, ``FloatType``, ... and the predefined ``real``,
``float64``, ...). Construction, fields, printing and the classes' methods
are Rust (``bela_codegen``); ``_sympy_bela.codegen.register_classes``
gives each class SymPy's ``_fields``, ``defaults``, ``not_in_args``,
``_construct_<field>`` and field attributes.
"""

from __future__ import annotations

import sys as _sys
from typing import Any, ClassVar

import sympy_bela._sympy_bela.codegen as _cg
from sympy_bela import _sympy_bela as _r
from sympy_bela.core.basic import Atom, Basic
from sympy_bela.core.containers import Tuple  # noqa: F401 - retained module-level alias
from sympy_bela.core.expr import Expr
from sympy_bela.core.numbers import Float, Integer, oo  # noqa: F401
from sympy_bela.core.relational import Ge, Gt, Le, Lt
from sympy_bela.core.symbol import Dummy, Symbol  # noqa: F401
from sympy_bela.core.sympify import SympifyError, _sympify, sympify  # noqa: F401
from sympy_bela.utilities.iterables import (  # noqa: F401 - native CSE source bindings
    filter_symbols,
    iterable,
    numbered_symbols,
)


def _mk_Tuple(args):
    """A ``Tuple`` of ``args``, Python strings made ``String``s."""
    return Node._construct_attrs(args)


class CodegenAST(Basic):
    """The base class of the AST nodes."""

    __slots__ = ()

    def __new__(cls, *args):
        return _cg.codegen_new(cls, *args)


class Token(CodegenAST):
    """The base class of the AST types: the fields in ``_fields`` are the
    arguments of ``__new__`` (in order or by keyword, a field missing taking
    its value from ``defaults``), each made by the class's
    ``_construct_<field>`` (in Rust for SymPy's classes)."""

    __slots__ = ()
    _fields: ClassVar[tuple[str, ...]] = ()
    defaults: ClassVar[dict[str, Any]] = {}
    not_in_args: ClassVar[list[str]] = []
    indented_args: ClassVar[list[str]] = ["body"]

    __new__ = _cg.codegen_new

    @property
    def is_Atom(self):
        return _cg.is_atom(self)

    def __getattr__(self, name):
        # The fields of a user subclass (SymPy's classes' fields are
        # properties).
        return _cg.getfield(self, name)

    @classmethod
    def _get_constructor(cls, attr):
        """The constructor of the field ``attr``."""
        return getattr(cls, f"_construct_{attr}", lambda x: x)

    @classmethod
    def _construct(cls, attr, arg):
        """The value of the field ``attr`` made from ``arg``."""
        if arg == None:
            return cls.defaults.get(attr, none)
        if isinstance(arg, Dummy):
            return arg
        return cls._get_constructor(attr)(arg)

    def _hashable_content(self):
        return tuple(getattr(self, attr) for attr in self._fields)

    def _joiner(self, k, indent_level):
        return (",\n" + " " * indent_level) if k in self.indented_args else ", "

    def _sympyrepr(self, printer, *args, joiner=", ", **kwargs):
        return _cg.sympyrepr(self, printer, joiner)

    def _sympystr(self, printer, *args, joiner=", ", **kwargs):
        return _cg.sympyrepr(self, printer, joiner)

    def __repr__(self):
        from sympy_bela.printing import srepr

        return srepr(self)


_r._native_install(Token, "Token")


class BreakToken(Token):
    """``break`` in C and Python (``exit`` in Fortran); ``break_``."""

    __slots__ = ()


class ContinueToken(Token):
    """``continue`` in C and Python (``cycle`` in Fortran); ``continue_``."""

    __slots__ = ()


class NoneToken(Token):
    """The AST's ``None``: ``none``, equal to Python's ``None``."""

    __slots__ = ()

    def __eq__(self, other):
        return other is None or isinstance(other, NoneToken)

    def _hashable_content(self):
        return ()

    __hash__ = Token.__hash__


class AssignmentBase(CodegenAST):
    """The base class of ``Assignment`` and ``AugmentedAssignment``."""

    __slots__ = ()

    def __new__(cls, lhs, rhs):
        return _cg.codegen_new(cls, lhs, rhs)

    @property
    def lhs(self):
        return self.args[0]

    @property
    def rhs(self):
        return self.args[1]


class Assignment(AssignmentBase):
    """``lhs := rhs``: an assignment for code generation."""

    __slots__ = ()
    op = ":="


class AugmentedAssignment(AssignmentBase):
    """The base class of the augmented assignments (``lhs op= rhs``)."""

    __slots__ = ()
    binop: str | None

    @property
    def op(self):
        return self.binop + "="


class AddAugmentedAssignment(AugmentedAssignment):
    __slots__ = ()
    binop = "+"


class SubAugmentedAssignment(AugmentedAssignment):
    __slots__ = ()
    binop = "-"


class MulAugmentedAssignment(AugmentedAssignment):
    __slots__ = ()
    binop = "*"


class DivAugmentedAssignment(AugmentedAssignment):
    __slots__ = ()
    binop = "/"


class ModAugmentedAssignment(AugmentedAssignment):
    __slots__ = ()
    binop = "%"


augassign_classes = {
    cls.binop: cls
    for cls in [
        AddAugmentedAssignment,
        SubAugmentedAssignment,
        MulAugmentedAssignment,
        DivAugmentedAssignment,
        ModAugmentedAssignment,
    ]
}


class CodeBlock(CodegenAST):
    """A block of code (statements, for now assignments)."""

    __slots__ = ()

    def __new__(cls, *args):
        return _cg.codegen_new(cls, *args)

    @property
    def left_hand_sides(self):
        """The left-hand sides of the assignments, in order."""
        return _cg.block_sides(self)[0]

    @property
    def right_hand_sides(self):
        """The right-hand sides of the assignments, in order."""
        return _cg.block_sides(self)[1]

    def __iter__(self):
        return iter(self.args)

    def _sympyrepr(self, printer, *args, **kwargs):
        return _cg.sympyrepr(self, printer, ", ")

    _sympystr = _sympyrepr

    @property
    def free_symbols(self):
        return _cg.block_free_symbols(self)


class For(Token):
    """``for target in iterable: body``."""

    __slots__ = ()


class String(Atom, Token):
    """A string of the AST (its text is not among its arguments)."""

    __slots__ = ()
    is_Atom = True

    @property
    def args(self):
        return ()

    @property
    def func(self):
        return lambda: self

    def _sympystr(self, printer, *args, **kwargs):
        return self.text

    def _latex(self, printer):
        from sympy_bela.printing.latex import latex_escape

        return rf'\texttt{{"{latex_escape(self.text)}"}}'


_r._native_install(String, "String")


class QuotedString(String):
    """A string that should be printed with quotes."""

    __slots__ = ()


class Comment(String):
    """A comment."""

    __slots__ = ()


class Node(Token):
    """A token with attributes (``attrs``)."""

    __slots__ = ()


class Type(Token):
    """A data type: ``Type('float')``."""

    __slots__ = ()

    def _sympystr(self, printer, *args, **kwargs):
        return str(self.name)

    def _check(self, value):
        pass

    def cast_check(self, value, rtol=None, atol=0, precision_targets=None):
        """``value`` cast to the type, raising ``ValueError`` if that
        changes it significantly or it is out of range."""
        return _cg.type_cast_check(self, value, rtol, atol)

    def _latex(self, printer):
        from sympy_bela.printing.latex import latex_escape

        type_name = latex_escape(self.__class__.__name__)
        name = latex_escape(self.name.text)
        return rf"\text{{{type_name}}}\left(\texttt{{{name}}}\right)"


class IntBaseType(Type):
    """The base class of the integer types."""

    __slots__ = ()

    def cast_nocheck(self, i):
        return _cg.type_cast_nocheck(self, i)


class _SizedIntType(IntBaseType):
    __slots__ = ()


class SignedIntType(_SizedIntType):
    """A signed integer type."""

    __slots__ = ()

    @property
    def min(self):
        return _cg.type_property(self, "min")

    @property
    def max(self):
        return _cg.type_property(self, "max")


class UnsignedIntType(_SizedIntType):
    """An unsigned integer type."""

    __slots__ = ()

    @property
    def min(self):
        return 0

    @property
    def max(self):
        return _cg.type_property(self, "max")


two = Integer(2)


class FloatBaseType(Type):
    """The base class of the floating point types."""

    __slots__ = ()

    def cast_nocheck(self, value):
        return _cg.type_cast_nocheck(self, value)


class FloatType(FloatBaseType):
    """A floating point type with ``nbits`` bits, ``nmant`` mantissa bits
    and ``nexp`` exponent bits."""

    __slots__ = ()

    @property
    def max_exponent(self):
        """The largest positive number n such that 2**(n - 1) is
        representable."""
        return _cg.type_property(self, "max_exponent")

    @property
    def min_exponent(self):
        """The lowest negative number n such that 2**(n - 1) is a valid
        normalized number."""
        return _cg.type_property(self, "min_exponent")

    @property
    def max(self):
        """The maximum value representable."""
        return _cg.type_property(self, "max")

    @property
    def tiny(self):
        """The smallest positive normalized number."""
        return _cg.type_property(self, "tiny")

    @property
    def eps(self):
        """The difference between 1.0 and the next representable value."""
        return _cg.type_property(self, "eps")

    @property
    def dig(self):
        """The number of decimal digits that are guaranteed to be
        preserved."""
        return _cg.type_property(self, "dig")

    @property
    def decimal_dig(self):
        """The number of digits needed to store and load without loss."""
        return _cg.type_property(self, "decimal_dig")


_r._native_install(FloatType, "FloatType")


class ComplexBaseType(FloatBaseType):
    __slots__ = ()


_r._native_install(ComplexBaseType, "ComplexBaseType")


class ComplexType(ComplexBaseType, FloatType):
    """A complex floating point type."""

    __slots__ = ()


class Attribute(Token):
    """An attribute (possibly parametrized), for a ``Node``."""

    __slots__ = ()

    def _sympystr(self, printer, *args, **kwargs):
        result = str(self.name)
        if self.parameters:
            params = ", ".join(
                printer._print(arg, *args, **kwargs) for arg in self.parameters
            )
            result += f"({params})"
        return result


class Variable(Node):
    """A variable: a symbol with a type, a value and attributes."""

    __slots__ = ()

    def _relation(self, rhs, op):
        try:
            rhs = _sympify(rhs)
        except SympifyError:
            raise TypeError(f"Invalid comparison {self} < {rhs}")
        return op(self, rhs, evaluate=False)

    def __lt__(self, other):
        return self._relation(other, Lt)

    def __le__(self, other):
        return self._relation(other, Le)

    def __ge__(self, other):
        return self._relation(other, Ge)

    def __gt__(self, other):
        return self._relation(other, Gt)

    __hash__ = Node.__hash__


_r._native_install(Variable, "Variable")


class Pointer(Variable):
    """A pointer variable."""

    __slots__ = ()

    def __getitem__(self, key):
        return _cg.pointer_getitem(self, key)


class Element(Token):
    """An element of a (possibly multidimensional) array."""

    __slots__ = ()


class Declaration(Token):
    """The declaration of a variable."""

    __slots__ = ()


class While(Token):
    """``while condition: body``."""

    __slots__ = ()


class Scope(Token):
    """A scope of code."""

    __slots__ = ()


class Stream(Token):
    """An output stream (``stdout``, ``stderr``)."""

    __slots__ = ()


class Print(Token):
    """A print command."""

    __slots__ = ()


class FunctionPrototype(Node):
    """A function prototype (a forward declaration)."""

    __slots__ = ()


_r._native_install(FunctionPrototype, "FunctionPrototype")


class FunctionDefinition(FunctionPrototype):
    """A function definition."""

    __slots__ = ()


_r._native_install(FunctionDefinition, "FunctionDefinition")


class Return(Token):
    """A return command."""

    __slots__ = ()


class FunctionCall(Token, Expr):
    """A call to a function."""

    __slots__ = ()

    __new__ = _cg.codegen_new


class Raise(Token):
    """``raise ...`` in Python, ``throw ...`` in C++."""

    __slots__ = ()


class RuntimeError_(Token):
    """``std::runtime_error`` in C++, ``RuntimeError`` in Python."""

    __slots__ = ()


_cg.register_classes(
    "ast",
    {
        c.__name__: c
        for c in (
            CodegenAST,
            Token,
            BreakToken,
            ContinueToken,
            NoneToken,
            Assignment,
            AddAugmentedAssignment,
            SubAugmentedAssignment,
            MulAugmentedAssignment,
            DivAugmentedAssignment,
            ModAugmentedAssignment,
            CodeBlock,
            For,
            String,
            QuotedString,
            Comment,
            Node,
            Type,
            IntBaseType,
            _SizedIntType,
            SignedIntType,
            UnsignedIntType,
            FloatBaseType,
            FloatType,
            ComplexBaseType,
            ComplexType,
            Attribute,
            Variable,
            Pointer,
            Element,
            Declaration,
            While,
            Scope,
            Stream,
            Print,
            FunctionPrototype,
            FunctionDefinition,
            Return,
            FunctionCall,
            Raise,
            RuntimeError_,
        )
    },
)

# The predefined instances are made after the classes are registered.
break_ = BreakToken()
continue_ = ContinueToken()
none = NoneToken()
stdout = Stream("stdout")
stderr = Stream("stderr")

# NumPy types:
intc = IntBaseType("intc")
intp = IntBaseType("intp")
int8 = SignedIntType("int8", 8)
int16 = SignedIntType("int16", 16)
int32 = SignedIntType("int32", 32)
int64 = SignedIntType("int64", 64)
uint8 = UnsignedIntType("uint8", 8)
uint16 = UnsignedIntType("uint16", 16)
uint32 = UnsignedIntType("uint32", 32)
uint64 = UnsignedIntType("uint64", 64)
float16 = FloatType("float16", 16, nexp=5, nmant=10)
float32 = FloatType("float32", 32, nexp=8, nmant=23)
float64 = FloatType("float64", 64, nexp=11, nmant=52)
float80 = FloatType("float80", 80, nexp=15, nmant=63)
float128 = FloatType("float128", 128, nexp=15, nmant=112)
float256 = FloatType("float256", 256, nexp=19, nmant=236)

complex64 = ComplexType(
    "complex64", nbits=64, **float32.kwargs(exclude=("name", "nbits"))
)
complex128 = ComplexType(
    "complex128", nbits=128, **float64.kwargs(exclude=("name", "nbits"))
)

# Generic types (precision may be chosen by code printers):
untyped = Type("untyped")
real = FloatBaseType("real")
integer = IntBaseType("integer")
complex_ = ComplexBaseType("complex")
bool_ = Type("bool")

value_const = Attribute("value_const")
pointer_const = Attribute("pointer_const")


# Shared-table methods; both adapters use the same kernels and signatures.
_r._native_install(Type, "Type")
_r._native_install(CodeBlock, "CodeBlock")
_r._native_install(Node, "Node")


# Shared-table operations.
aug_assign = _r._native_function("aug_assign", _sys.modules[__name__])
