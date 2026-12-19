"""SymPy's ``sympy.core.numbers``: the number classes and constants.

The constructors and methods are Rust (``sympy_bela._sympy_bela.core.numbers``),
bound here to SymPy's classes.
"""

from __future__ import annotations

import sympy_bela._sympy_bela as _r
import sympy_bela._sympy_bela.core.numbers as _n
from sympy_bela._sympy_bela.core.numbers import (  # noqa: F401
    _float_rebuild,
    _float_tuple,
    _mpf_fraction,
    int_valued,
)
from sympy_bela.core.expr import AtomicExpr
from sympy_bela.core.sympify import sympify  # noqa: F401 - live AlgebraicNumber binding
from sympy_bela.kind import NumberKind

_special = _r.special


class Number(AtomicExpr):
    __slots__ = ()
    is_commutative = True
    is_Number = True
    kind = NumberKind

    __new__ = _n.number_new

    def __floor__(self):
        return self.floor()

    def __ceil__(self):
        return self.ceiling()

    def __bool__(self):
        return not self.is_zero

    def __mod__(self, other):
        return _n.number_mod(self, other, False)

    def __rmod__(self, other):
        return _n.number_mod(self, other, True)

    def __divmod__(self, other):
        return _n.number_divmod(self, other, False)

    def __rdivmod__(self, other):
        return _n.number_divmod(self, other, True)


_r._native_install(Number, "Number")


class Rational(Number):
    """A rational number ``p/q``: ``Rational(1, 3)``, ``Rational("1/3")``,
    ``Rational(0.5)`` (the float's exact value)."""

    __slots__ = ()
    is_integer = False
    is_rational = True
    is_real = True
    is_Rational = True

    __new__ = _n.rational_new
    p = _r.Base._p
    q = _r.Base._q

    # As SymPy's (and ``numbers.Rational``'s): properties, Python ints.
    numerator = _r.Base._p
    denominator = _r.Base._q

    def __reduce__(self):
        return (Rational, (self.p, self.q))

    def _mpmath_(self, prec, rnd):
        """The value as an ``mpmath.mpf`` (how mpmath converts it)."""
        import mpmath

        return mpmath.make_mpf(mpmath.libmp.from_rational(self.p, self.q, prec, rnd))


class Integer(Rational):
    __slots__ = ()
    q = 1
    is_integer = True
    is_Integer = True

    __new__ = _n.integer_new

    # Exact, rather than Expr.__int__'s general conversion.
    def __int__(self) -> int:
        return self._p

    def __index__(self) -> int:
        return self._p

    def __divmod__(self, other):
        return _n.integer_divmod(self, other, False)

    def __rdivmod__(self, other):
        return _n.integer_divmod(self, other, True)

    def __floordiv__(self, other):
        return _n.integer_floordiv(self, other)

    def __rfloordiv__(self, other):
        return _n.integer_rfloordiv(self, other)

    def __and__(self, o):
        return _n.integer_bitop(self, o, "and", False)

    def __rand__(self, o):
        return _n.integer_bitop(self, o, "and", True)

    def __or__(self, o):
        return _n.integer_bitop(self, o, "or", False)

    def __ror__(self, o):
        return _n.integer_bitop(self, o, "or", True)

    def __xor__(self, o):
        return _n.integer_bitop(self, o, "xor", False)

    def __rxor__(self, o):
        return _n.integer_bitop(self, o, "xor", True)

    def __lshift__(self, o):
        return _n.integer_bitop(self, o, "lshift", False)

    def __rlshift__(self, o):
        return _n.integer_bitop(self, o, "lshift", True)

    def __rshift__(self, o):
        return _n.integer_bitop(self, o, "rshift", False)

    def __rrshift__(self, o):
        return _n.integer_bitop(self, o, "rshift", True)

    def __invert__(self):
        return _n.integer_invert(self)

    def __reduce__(self):
        return (Integer, (self.p,))


class IntegerConstant(Integer):
    __slots__ = ()


class RationalConstant(Rational):
    __slots__ = ()


class Zero(IntegerConstant):
    __slots__ = ()
    is_negative = False
    is_positive = False
    is_zero = True

    def __new__(cls):
        return _r.Integer(0)

    def __reduce__(self):
        return (Zero, ())


class One(IntegerConstant):
    __slots__ = ()
    is_positive = True

    def __new__(cls):
        return _r.Integer(1)

    def __reduce__(self):
        return (One, ())


class NegativeOne(IntegerConstant):
    __slots__ = ()

    def __new__(cls):
        return _r.Integer(-1)

    def __reduce__(self):
        return (NegativeOne, ())


class Half(RationalConstant):
    __slots__ = ()

    def __new__(cls):
        return _r.Rational(1, 2)

    def __reduce__(self):
        return (Half, ())


class Float(Number):
    """An arbitrary-precision binary floating-point number, as SymPy's
    ``Float``: ``Float(num, dps=None, precision=None)``."""

    __slots__ = ()
    is_extended_real = True
    is_irrational = None
    is_rational = None
    is_real = True
    is_Float = True

    __new__ = _n.float_new
    _new = classmethod(_n.float_new_mpf)
    _mpf_ = _r.Base._float_mpf
    _prec = _r.Base._float_prec

    @property
    def num(self):
        import mpmath

        return mpmath.mpf(self._mpf_)

    def __getnewargs_ex__(self):
        return _n.float_getnewargs_ex(self)

    def __reduce__(self):
        return _n.float_reduce(self)

    def __int__(self):
        return _n.float_int(self)

    def __format__(self, format_spec):
        return _n.float_format(self, format_spec)


class Infinity(Number):
    __slots__ = ()
    is_complex = False
    is_extended_positive = True
    is_extended_real = True
    is_infinite = True
    is_prime = False

    def __new__(cls):
        return _special("oo")


class NegativeInfinity(Number):
    __slots__ = ()
    is_complex = False
    is_extended_negative = True
    is_extended_real = True
    is_infinite = True
    is_prime = False

    def __new__(cls):
        return _special("-oo")


class NaN(Number):
    __slots__ = ()
    is_algebraic = None
    is_extended_real = None
    is_finite = None
    is_integer = None
    is_negative = None
    is_positive = None
    is_prime = None
    is_rational = None
    is_real = None
    is_transcendental = None
    is_zero = None

    def __new__(cls):
        return _special("nan")


class ComplexInfinity(AtomicExpr):
    __slots__ = ()
    is_commutative = True
    is_complex = False
    is_extended_real = False
    is_infinite = True
    is_prime = False
    kind = NumberKind

    def __new__(cls):
        return _special("zoo")


class ImaginaryUnit(AtomicExpr):
    __slots__ = ()
    is_algebraic = True
    is_commutative = True
    is_finite = True
    is_imaginary = True
    is_transcendental = False
    kind = NumberKind
    # (fzero, fone): mpmath's value
    _mpc_ = ((0, 0, 0, 0), (0, 1, 0, 1))

    def __new__(cls):
        return _special("I")


class NumberSymbol(AtomicExpr):
    # Each built-in constant supplies its exact __int__ below, as in SymPy;
    # Expr.__int__ would unnecessarily evaluate, round and compare it.
    __slots__ = ()
    is_commutative = True
    is_finite = True
    kind = NumberKind
    is_NumberSymbol = True

    def _eval_evalf(self, prec):
        return Float._new(self._as_mpf_val(prec), prec)


class Pi(NumberSymbol):
    __slots__ = ()
    is_algebraic = False
    is_irrational = True
    is_negative = False
    is_positive = True
    is_real = True
    is_transcendental = True

    def __new__(cls):
        return _special("pi")

    def __int__(self):
        return 3


class Exp1(NumberSymbol):
    __slots__ = ()
    is_algebraic = False
    is_irrational = True
    is_negative = False
    is_positive = True
    is_real = True
    is_transcendental = True

    def __new__(cls):
        return _special("E")

    def __int__(self):
        return 2


class EulerGamma(NumberSymbol):
    __slots__ = ()
    is_irrational = None
    is_negative = False
    is_positive = True
    is_real = True

    def __new__(cls):
        return _special("EulerGamma")

    def __int__(self):
        return 0


class Catalan(NumberSymbol):
    __slots__ = ()
    is_irrational = None
    is_negative = False
    is_positive = True
    is_real = True

    def __new__(cls):
        return _special("Catalan")

    def __int__(self):
        return 0


class GoldenRatio(NumberSymbol):
    __slots__ = ()
    is_algebraic = True
    is_irrational = True
    is_negative = False
    is_positive = True
    is_real = True
    is_transcendental = False

    def __new__(cls):
        return _special("GoldenRatio")

    def __int__(self):
        return 1

    def _eval_expand_func(self, **hints):
        return _n.golden_ratio_expanded()

    _eval_rewrite_as_sqrt = _eval_expand_func


class TribonacciConstant(NumberSymbol):
    __slots__ = ()
    is_algebraic = True
    is_irrational = True
    is_negative = False
    is_positive = True
    is_real = True
    is_transcendental = False

    def __new__(cls):
        return _special("TribonacciConstant")

    def __int__(self):
        return 1

    def _eval_expand_func(self, **hints):
        return _n.tribonacci_expanded()

    _eval_rewrite_as_sqrt = _eval_expand_func


RealNumber = Float

_CONSTANTS = {
    "E": "Exp1",
    "I": "ImaginaryUnit",
    "nan": "NaN",
    "oo": "Infinity",
    "pi": "Pi",
    "zoo": "ComplexInfinity",
}


def __getattr__(name):
    # `AlgebraicNumber` lives with the number fields, which need the polys.
    if name == "AlgebraicNumber":
        from sympy_bela.polys.numberfields.algebraicnumber import AlgebraicNumber

        return AlgebraicNumber
    if name == "_illegal":
        from sympy_bela.core.singleton import S

        return (S.NaN, S.Infinity, S.NegativeInfinity, S.ComplexInfinity)
    if name in _CONSTANTS:
        # SymPy's module-level constants, the singletons
        from sympy_bela.core.singleton import S

        return getattr(S, _CONSTANTS[name])
    raise AttributeError(f"module {__name__!r} has no attribute {name!r}")


def _register_classes():
    """Register the number classes with Python's numeric tower, as SymPy
    does (``isinstance(Float(1), numbers.Real)``)."""
    import numbers

    numbers.Number.register(Number)
    numbers.Real.register(Float)
    numbers.Rational.register(Rational)
    numbers.Integral.register(Integer)


_register_classes()

for _native_class in (
    Pi,
    Exp1,
    GoldenRatio,
    EulerGamma,
    Catalan,
    TribonacciConstant,
    Rational,
    Integer,
    Float,
    Infinity,
    NegativeInfinity,
    NaN,
    ImaginaryUnit,
):
    _r._native_install(_native_class, _native_class.__name__)


# The core modules after this one, loaded in order.
__import__("sympy_bela.core.relational")

import sys as _h4sys

from sympy_bela import _sympy_bela as _h4

comp = _h4._native_function("comp", _h4sys.modules[__name__])
del _h4, _h4sys

from sympy_bela import _sympy_bela as _cm4

_cm4._native_install(Rational, "Rational")
_cm4._native_install(One, "One")
del _cm4

mpf_norm = _r._native_function("mpf_norm", __import__("sys").modules[__name__])

equal_valued = _r._native_function("equal_valued", __import__("sys").modules[__name__])
all_close = _r._native_function("all_close", __import__("sys").modules[__name__])


# Shared-table operations (scaffolded by just/native/new_op.py).

_r._native_install(ComplexInfinity, "ComplexInfinity")


# Shared-table operations (scaffolded by just/native/new_op.py).

_r._native_install(NumberSymbol, "NumberSymbol")
# Retain the adopted-master NaN ordering override when Number gains sort_key.
_r._native_install(NaN, "NaN")


# Shared-table operations (scaffolded by just/native/new_op.py).
import sys as _sys

seterr = _r._native_function("seterr", _sys.modules[__name__])


# Shared-table operations (scaffolded by just/native/new_op.py).
_r._native_install(Float, "Float")
