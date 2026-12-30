"""From SageMath to Bela."""

import operator
import sys

import sage.all as sage
from sage.rings.complex_mpfr import ComplexField_class
from sage.rings.polynomial.multi_polynomial_ring_base import MPolynomialRing_base
from sage.rings.polynomial.polynomial_ring import PolynomialRing_generic
from sage.rings.real_mpfr import RealField_class
from sage.structure.element import Element, Matrix, Vector
from sage.symbolic.function import BuiltinFunction, Function
from sage.symbolic.operators import FDerivativeOperator, add_vararg, mul_vararg

from sympy_bela import sympy as bela
from sympy_bela.sage._errors import ConversionError
from sympy_bela.sage._functions import function_to_bela
from sympy_bela.sage._symbols import (
    RELATIONS,
    Assumptions,
    Names,
    approach_facts,
    is_expression,
    is_variable,
    step_facts,
    variable,
)
from sympy_bela.sage._unevaluated import INVERSE_LAPLACE, LAPLACE

_ARITHMETIC = {
    add_vararg: bela.Add,
    mul_vararg: bela.Mul,
    operator.add: bela.Add,
    operator.mul: bela.Mul,
    operator.pow: bela.Pow,
}
_RELATIONS = {
    operator.eq: bela.Eq,
    operator.ne: bela.Ne,
    operator.lt: bela.Lt,
    operator.le: bela.Le,
    operator.gt: bela.Gt,
    operator.ge: bela.Ge,
}
assert set(_RELATIONS) == RELATIONS
# By their printed names: some of these are classes, some expressions.
_CONSTANTS = {
    "pi": bela.pi,
    "golden_ratio": bela.GoldenRatio,
    "euler_gamma": bela.EulerGamma,
    "catalan": bela.Catalan,
    "log2": bela.log(2),
    "NaN": bela.nan,
}
_DIRECTIONS = {"plus": "+", "minus": "-"}
_POLYNOMIAL_RINGS = (PolynomialRing_generic, MPolynomialRing_base)


def symbolic_classes(module):
    return tuple(
        found
        for name in ("Basic", "MatrixBase")
        if isinstance(found := getattr(module, name, None), type)
    )


def refuse_symbolic(obj):
    """`TypeError` for an object of Bela or of SymPy, without importing SymPy."""
    if isinstance(obj, symbolic_classes(bela)):
        raise TypeError("this object already belongs to Bela")
    refuse_sympy(obj)


def refuse_sympy(obj):
    module = sys.modules.get("sympy")
    if module is None or isinstance(obj, symbolic_classes(bela)):
        return
    if isinstance(obj, symbolic_classes(module)):
        raise TypeError(
            "this object belongs to SymPy, and the two libraries are not mixed; "
            "convert it with SageMath first"
        )


def to_bela(obj, assumptions=True):
    """The object of Bela that means the same as `obj` of SageMath.

    Numbers, symbolic expressions, relations, matrices, vectors, and lists,
    tuples, and dictionaries of these are converted. A symbol gets what the
    session assumes about its variable, unless `assumptions` is false.
    Relations between two variables are not passed on.

    An object without a faithful counterpart raises `ConversionError`.
    """
    facts = Assumptions().facts if assumptions else {}
    return Converter(facts).convert(obj)


class Converter:
    """One conversion: equal names are equal symbols in it."""

    def __init__(self, facts=None, names=None):
        self.names = names or Names(facts)

    def convert(self, obj):
        refuse_symbolic(obj)
        if isinstance(obj, (list, tuple)):
            return type(obj)([self.convert(item) for item in obj])
        if isinstance(obj, dict):
            return {self.convert(k): self.convert(v) for k, v in obj.items()}
        if is_expression(obj):
            return self._build(self._expression, obj)
        if isinstance(obj, Matrix):
            entries = [self.convert(entry) for entry in obj.list()]
            return bela.Matrix(obj.nrows(), obj.ncols(), entries)
        if isinstance(obj, Element) and isinstance(obj.parent(), _POLYNOMIAL_RINGS):
            return self._polynomial(obj)
        if isinstance(obj, Vector):
            return bela.Matrix(len(obj), 1, [self.convert(entry) for entry in obj])
        return number_to_bela(obj)

    def _polynomial(self, obj):
        """An element of a polynomial ring, with its variables as symbols."""
        if obj.parent().characteristic() != 0:
            raise ConversionError("a polynomial over a finite ring")
        symbols = [self.names.symbol(variable(str(g))) for g in obj.parent().gens()]
        terms = []
        for exponents, coefficient in obj.dict().items():
            if len(symbols) == 1:
                exponents = (exponents,)
            powers = [s ** int(e) for s, e in zip(symbols, exponents, strict=True)]
            terms.append(bela.Mul(self.convert(coefficient), *powers))
        return bela.Add(*terms)

    def _build(self, function, *arguments):
        """Bela refuses some arguments that SageMath allows."""
        try:
            return function(*arguments)
        except (ConversionError, RecursionError):
            raise
        except (TypeError, ValueError, NotImplementedError, ArithmeticError) as error:
            raise ConversionError(f"Bela does not accept this: {error}") from error

    def _expression(self, obj):
        if hasattr(obj.parent(), "arguments"):
            symbols = tuple(self.names.symbol(v) for v in obj.arguments())
            return bela.Lambda(symbols, self.expression(sage.SR(obj)))
        return self.expression(obj)

    def expression(self, obj):
        if obj.is_symbol():
            return self.names.symbol(obj)
        op = obj.operator()
        if op is None:
            return self._atom(obj)
        if op in _ARITHMETIC:
            return _ARITHMETIC[op](*[self.expression(a) for a in obj.operands()])
        if op in _RELATIONS:
            left, right = (self.expression(a) for a in obj.operands())
            return _RELATIONS[op](left, right, evaluate=False)
        if op is tuple:
            return tuple(self.expression(a) for a in obj.operands())
        if isinstance(op, FDerivativeOperator):
            return self._derivative(op, obj.operands())
        if isinstance(op, Function):
            return self.apply(op, obj)
        raise ConversionError(f"no counterpart of {obj} in Bela")

    def _atom(self, obj):
        constant = _CONSTANTS.get(str(obj))
        if constant is not None:
            return constant
        try:
            value = obj.pyobject()
        except TypeError:
            raise ConversionError(f"no counterpart of {obj} in Bela") from None
        if is_expression(value) or type(value).__module__ == "sage.symbolic.constants":
            raise ConversionError(f"Bela has no constant for {obj}")
        return number_to_bela(value)

    def apply(self, op, obj):
        """A function with its arguments."""
        name = op.name()
        if op in (LAPLACE, INVERSE_LAPLACE):
            return self.transform(op, *obj.operands())
        if not isinstance(op, BuiltinFunction):
            arguments = [self.expression(a) for a in obj.operands()]
            return self.names.function(op)(*arguments)
        special = _SPECIAL.get(name)
        if special is not None:
            return special(self, obj)
        return function_to_bela(name, [self.expression(a) for a in obj.operands()])

    def bound(self, obj, old, facts):
        """An expression, and the symbol of the variable that is bound in it."""
        if not is_variable(old):
            raise ConversionError(f"{old} is not a variable")
        with self.names.binding(old, facts) as symbol:
            return self.expression(obj), symbol

    def transform(self, op, body, old, new):
        new = self.expression(new)
        # A Laplace transform integrates over all times from 0. They are not
        # called positive: a Dirac delta at 0 counts in full.
        facts = {"nonnegative": True} if op == LAPLACE else {}
        body, old = self.bound(body, old, facts)
        if op == LAPLACE:
            return bela.LaplaceTransform(body, old, new)
        return bela.InverseLaplaceTransform(body, old, new, None)

    def _derivative(self, op, operands):
        """`D[0, 0, 1](f)(a, b)`: a `Derivative`, or its value at a point."""
        function, positions = op.function(), op.parameter_set()
        if function in (LAPLACE, INVERSE_LAPLACE):
            return self._transform_derivative(function, positions, operands)
        arguments = [self.expression(a) for a in operands]
        inner, substituted = list(arguments), {}
        for i in sorted(set(positions)):
            argument = arguments[i]
            others = arguments[:i] + arguments[i + 1 :]
            if not argument.is_Symbol or any(
                argument in o.free_symbols for o in others
            ):
                substituted[i] = inner[i] = bela.Dummy(f"xi_{i + 1}")
        if isinstance(function, BuiltinFunction):
            name = function.name()
            if name in _SPECIAL:
                raise ConversionError(f"no counterpart of the derivative of {name}")
            if name == "dirac_delta":
                return bela.DiracDelta(arguments[0], len(positions))
            value = function_to_bela(name, inner)
        else:
            value = self.names.function(function)(*inner)
        value = bela.Derivative(value, *[inner[i] for i in positions])
        if not substituted:
            return value
        return bela.Subs(
            value,
            tuple(substituted.values()),
            tuple(arguments[i] for i in substituted),
        )

    def _transform_derivative(self, function, positions, operands):
        """The derivative in the new variable, the only one that is free."""
        body, old, new = operands
        if set(positions) != {2}:
            raise ConversionError(f"no counterpart of this derivative of {function}")
        if is_variable(new):
            value = self.transform(function, body, old, new)
            return bela.Derivative(value, (self.expression(new), len(positions)))
        place = sage.SR.symbol()
        value = self.transform(function, body, old, place)
        symbol = self.expression(place)
        value = bela.Derivative(value, (symbol, len(positions)))
        return bela.Subs(value, symbol, self.expression(new))

    # Functions that bind a variable.

    def integral(self, body, variable, *ends):
        """The integrand, and the symbol with its converted endpoints."""
        if not ends:
            return self.expression(body), (self.expression(variable),)
        ends = [self.convert(e) for e in ends]
        body, symbol = self.bound(body, variable, {})
        return body, (symbol, *ends)

    def steps(self, body, variable, *ends):
        """The same for a sum or a product."""
        ends = [self.expression(e) for e in ends]
        body, symbol = self.bound(body, variable, step_facts(*ends))
        return body, (symbol, *ends)

    def approach(self, body, variable, point):
        """The same for a limit; `point` is converted already."""
        facts = self.names.facts(variable)
        return self.bound(body, variable, approach_facts(point, facts))

    def _integral(self, obj):
        return bela.Integral(*self.integral(*obj.operands()))

    def _sum(self, obj):
        return bela.Sum(*self.steps(*obj.operands()))

    def _product(self, obj):
        return bela.Product(*self.steps(*obj.operands()))

    def _limit(self, obj):
        body, variable, point, *direction = obj.operands()
        direction = _DIRECTIONS[str(direction[0])] if direction else "+-"
        point = self.expression(point)
        body, symbol = self.approach(body, variable, point)
        return bela.Limit(body, symbol, point, direction)

    # Functions that need more than their converted arguments.

    def _cases(self, obj):
        clauses = []
        for clause in obj.operands()[0].operands():
            condition, value = clause.operands()
            clauses.append((self.expression(value), self._condition(condition)))
        return bela.Piecewise(*clauses)

    def _condition(self, condition):
        if condition.is_relational():
            return self.expression(condition)
        if condition == 1:
            return bela.true
        if condition == 0:
            return bela.false
        raise ConversionError(f"{condition} is no condition")

    def _piecewise(self, obj):
        variable = self.expression(obj.operands()[1])
        clauses = [
            (self.expression(sage.SR(value)), self._domain(domain, variable))
            for domain, value in zip(obj.domains(), obj.expressions(), strict=True)
        ]
        return bela.Piecewise(*clauses)

    def _domain(self, domain, variable):
        parts = []
        for interval in domain:
            low, high = (
                number_to_bela(interval.lower()),
                number_to_bela(interval.upper()),
            )
            if low == high:
                parts.append(bela.Eq(variable, low))
                continue
            ends = []
            if low != -bela.oo:
                closed = interval.lower_closed()
                ends.append(variable >= low if closed else variable > low)
            if high != bela.oo:
                closed = interval.upper_closed()
                ends.append(variable <= high if closed else variable < high)
            parts.append(bela.And(*ends))
        return bela.Or(*parts)

    def _root(self, obj):
        polynomial, index = obj.operands()
        [variable] = polynomial.variables() or [None]
        if variable is None or not index.is_integer():
            raise ConversionError(f"no counterpart of {obj} in Bela")
        return bela.CRootOf(
            self.expression(polynomial), self.names.symbol(variable), int(index)
        )

    def _order(self, obj):
        argument = self.expression(obj.operands()[0])
        order = bela.Order(argument)
        if order.expr != argument or any(point != 0 for point in order.point):
            raise ConversionError("Order is converted only for a power at 0")
        return order


_SPECIAL = {
    "integrate": Converter._integral,
    "sum": Converter._sum,
    "product": Converter._product,
    "limit": Converter._limit,
    "cases": Converter._cases,
    "piecewise": Converter._piecewise,
    "complex_root_of": Converter._root,
    "Order": Converter._order,
}


def _float(value, precision):
    """A Float with exactly this value and number of bits."""
    if value.is_NaN():
        return bela.nan
    if value.is_infinity():
        return bela.oo if value > 0 else -bela.oo
    sign, mantissa, exponent = value.sign_mantissa_exponent()
    mantissa = int(mantissa)
    if not mantissa:
        return bela.Float(0, precision=precision)
    return bela.Float(
        (int(sign < 0), mantissa, int(exponent), mantissa.bit_length()),
        precision=precision,
    )


def _complex(real, imaginary):
    return number_to_bela(real) + number_to_bela(imaginary) * bela.I


def _algebraic(obj):
    """An algebraic number written with roots, compared with the original."""
    number = sage.QQbar(obj)
    written = number.radical_expression()
    if not is_expression(written):
        raise ConversionError(
            f"SageMath cannot write the algebraic number {obj} with roots"
        )
    value = Converter().expression(written)
    real, imaginary = (str(part) for part in value.evalf(30).as_real_imag())
    if (
        abs(sage.ComplexField(100)(number) - sage.ComplexField(100)(real, imaginary))
        > 1e-20
    ):
        raise ConversionError(f"the roots do not give the algebraic number {obj}")
    return value


def number_to_bela(obj):
    """A number of SageMath or Python."""
    if obj is True or obj is False:
        return obj
    if isinstance(obj, int):
        return bela.Integer(obj)
    if isinstance(obj, float):
        return _float(sage.RR(obj), 53)
    if isinstance(obj, complex):
        return _complex(obj.real, obj.imag)
    if not isinstance(obj, Element):
        raise ConversionError(f"no counterpart of {type(obj).__name__} in Bela")
    parent = obj.parent()
    if parent is sage.ZZ:
        return bela.Integer(int(obj))
    if parent is sage.QQ:
        return bela.Rational(int(obj.numerator()), int(obj.denominator()))
    if parent is sage.RDF:
        return _float(sage.RR(obj), 53)
    if parent is sage.CDF:
        return _complex(obj.real(), obj.imag())
    # Compared by class: SageMath finds the unsigned infinity equal to `oo`.
    if isinstance(obj, type(sage.oo)):
        return bela.oo
    if isinstance(obj, type(-sage.oo)):
        return -bela.oo
    if isinstance(obj, type(sage.unsigned_infinity)):
        return bela.zoo
    if parent in (sage.AA, sage.QQbar) or parent in sage.NumberFields():
        if parent is sage.I.parent():
            return _complex(obj.real(), obj.imag())
        try:
            return _algebraic(obj)
        except ValueError as error:
            raise ConversionError(str(error)) from error
    if isinstance(parent, RealField_class):
        return _float(obj, int(parent.precision()))
    if isinstance(parent, ComplexField_class):
        return _complex(obj.real(), obj.imag())
    raise ConversionError(f"no exact counterpart of an element of {parent} in Bela")
