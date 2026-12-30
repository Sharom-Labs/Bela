"""SymPy's ``sympy.logic.boolalg`` classes and functions, which are core in bela.

The operators, constructors and functions are Rust
(``sympy_bela._sympy_bela.core.boolalg``), bound here to SymPy's classes.
"""

from __future__ import annotations

import sys

import sympy_bela._sympy_bela as _r
import sympy_bela._sympy_bela.core.boolalg as _bl
import sympy_bela._sympy_bela.simplify as _simp
from sympy_bela.core._application import Application
from sympy_bela.core._boolalg._sage import to_sage
from sympy_bela.core._operations import LatticeOp
from sympy_bela.core.basic import Basic
from sympy_bela.core.expr import _NoAttr
from sympy_bela.kind import BooleanKind

as_Boolean = _r._native_function("as_Boolean", sys.modules[__name__])
bool_maxterm = _r._native_function("bool_maxterm", sys.modules[__name__])
bool_minterm = _r._native_function("bool_minterm", sys.modules[__name__])
bool_monomial = _r._native_function("bool_monomial", sys.modules[__name__])
conjuncts = _r._native_function("conjuncts", sys.modules[__name__])
disjuncts = _r._native_function("disjuncts", sys.modules[__name__])
truth_table = _r._native_function("truth_table", sys.modules[__name__])
POSform = _r._native_function("POSform", sys.modules[__name__])
SOPform = _r._native_function("SOPform", sys.modules[__name__])
distribute_and_over_or = _r._native_function(
    "distribute_and_over_or", sys.modules[__name__]
)
distribute_or_over_and = _r._native_function(
    "distribute_or_over_and", sys.modules[__name__]
)
eliminate_implications = _r._native_function(
    "eliminate_implications", sys.modules[__name__]
)
is_cnf = _r._native_function("is_cnf", sys.modules[__name__])
is_dnf = _r._native_function("is_dnf", sys.modules[__name__])
is_literal = _r._native_function("is_literal", sys.modules[__name__])
is_nnf = _r._native_function("is_nnf", sys.modules[__name__])
simplify_logic = _r._native_function("simplify_logic", sys.modules[__name__])
to_cnf = _r._native_function("to_cnf", sys.modules[__name__])
to_dnf = _r._native_function("to_dnf", sys.modules[__name__])
to_nnf = _r._native_function("to_nnf", sys.modules[__name__])


class Boolean(Basic):
    """A truth value or proposition, as SymPy's ``Boolean``: ``&``, ``|``,
    ``~``, ``^``, ``>>`` and ``<<`` build ``And``, ``Or``, ``Not``, ``Xor``
    and ``Implies``."""

    __slots__ = ()
    kind = BooleanKind
    binary_symbols = property(_bl.binary_symbols)

    def __and__(self, other):
        return _bl.boolean_and(self, other)

    def __or__(self, other):
        return _bl.boolean_or(self, other)

    def __xor__(self, other):
        return _bl.boolean_xor(self, other)

    def __rshift__(self, other):
        return _bl.boolean_rshift(self, other)

    def __lshift__(self, other):
        return _bl.boolean_lshift(self, other)

    def __invert__(self):
        return _bl.boolean_invert(self)

    __rand__ = __and__
    __ror__ = __or__
    __rxor__ = __xor__
    __rrshift__ = __lshift__
    __rlshift__ = __rshift__

    def simplify(self, **kwargs):
        return _simp.simplify(self, **kwargs)

    def to_anf(self, deep=True):
        """The algebraic normal form (see ``to_anf``)."""
        return (
            BooleanFunction.to_anf(self, deep)
            if isinstance(self, BooleanFunction)
            else self
        )


class BooleanAtom(Boolean):
    """``true`` or ``false``."""

    __slots__ = ()
    is_Boolean = True
    is_Atom = True
    _op_priority = 11

    diff = _NoAttr()
    is_comparable = False
    # Expr methods, not Basic ones (Symbol is a Boolean too, so these go
    # on the Boolean classes that aren't expressions).
    as_real_imag = _NoAttr()
    as_numer_denom = _NoAttr()

    canonical = property(lambda self: self)

    __add__ = __radd__ = __sub__ = __rsub__ = _bl.atom_noop
    __mul__ = __rmul__ = __truediv__ = __rtruediv__ = _bl.atom_noop
    __pow__ = __rpow__ = __mod__ = __rmod__ = _bl.atom_noop
    __floordiv__ = __rfloordiv__ = __neg__ = __pos__ = __abs__ = _bl.atom_noop
    __lt__ = __le__ = __gt__ = __ge__ = _bl.atom_compare

    def __reduce__(self):
        return (type(self), ())


class BooleanTrue(BooleanAtom):
    """SymPy's ``true``."""

    __slots__ = ()

    def __new__(cls):
        return _r.special("True")

    def __bool__(self):
        return True

    def __hash__(self):
        return hash(True)

    __eq__ = _r.Base.__eq__
    negated = property(lambda self: S.false)


class BooleanFalse(BooleanAtom):
    """SymPy's ``false``."""

    __slots__ = ()

    def __new__(cls):
        return _r.special("False")

    def __bool__(self):
        return False

    def __hash__(self):
        return hash(False)

    __eq__ = _r.Base.__eq__
    negated = property(lambda self: S.true)


class BooleanFunction(Application, Boolean):
    """A function of truth values: ``And``, ``Or``, ``Not``, ``Xor``,
    ``Implies`` and ``Equivalent``."""

    __slots__ = ()
    is_Boolean = True
    expand = _NoAttr()
    is_comparable = False
    as_real_imag = _NoAttr()
    as_numer_denom = _NoAttr()

    # Constructors follow the explicit flag or the global evaluation setting.
    _always_evaluate = False

    __new__ = _bl.function_new
    # SymPy's `BooleanFunction.__lt__` (also the reflected `x < Or(y, z)`).
    __lt__ = __le__ = __gt__ = __ge__ = _bl.atom_compare

    def __reduce__(self):
        return _rel.logic_reduce(self)


_r._native_install(Boolean, "Boolean")
_r._native_install(BooleanFunction, "BooleanFunction")


class And(LatticeOp, BooleanFunction):
    """Logical AND: ``x & y``."""

    __slots__ = ()
    __new__ = BooleanFunction.__new__
    zero = property(lambda self: S.false)
    identity = property(lambda self: S.true)
    _sage_ = to_sage

    def _eval_rewrite_as_Nor(self, *args, **kwargs):
        return _bl.rewrite_negated(self, "Nor")


class Or(LatticeOp, BooleanFunction):
    """Logical OR: ``x | y``."""

    __slots__ = ()
    __new__ = BooleanFunction.__new__
    zero = property(lambda self: S.true)
    identity = property(lambda self: S.false)
    _sage_ = to_sage

    def _eval_rewrite_as_Nand(self, *args, **kwargs):
        return _bl.rewrite_negated(self, "Nand")


class Not(BooleanFunction):
    """Logical NOT: ``~x``."""

    __slots__ = ()
    is_Not = True


class Xor(BooleanFunction):
    """Logical XOR: ``x ^ y``."""

    __slots__ = ()
    __new__ = _bl.xor_new


class Implies(BooleanFunction):
    """``Implies(a, b)``: ``a >> b``."""

    __slots__ = ()


class ITE(BooleanFunction):
    """If-then-else: ``ITE(a, b, c)`` is ``b`` if ``a`` is true, else
    ``c``."""

    __slots__ = ()


class Equivalent(BooleanFunction):
    """``Equivalent(*args)``: all true or all false."""

    __slots__ = ()


# The core modules after this one, loaded in order before the names
# used from them are imported.
__import__("sympy_bela.core.symbol")
import sympy_bela._sympy_bela.core.relational as _rel
from sympy_bela.core.singleton import S

for _l4class in (
    Boolean,
    BooleanAtom,
    BooleanTrue,
    BooleanFalse,
    BooleanFunction,
    And,
    Or,
    Not,
    Implies,
    ITE,
    Equivalent,
    Xor,
):
    _r._native_install(_l4class, _l4class.__name__)
del _l4class
