"""From Bela to SageMath."""

import operator

import sage.all as sage
from sage.functions.other import symbolic_limit
from sage.structure.element import Element

from sympy_bela import sympy as bela
from sympy_bela.sage._errors import ConversionError
from sympy_bela.sage._evaluable import evaluable
from sympy_bela.sage._functions import TO_SAGE
from sympy_bela.sage._symbols import Names
from sympy_bela.sage._to_bela import refuse_sympy
from sympy_bela.sage._unevaluated import INVERSE_LAPLACE, LAPLACE, unevaluated

_RELATIONS = (
    (bela.Eq, operator.eq),
    (bela.Ne, operator.ne),
    (bela.StrictLessThan, operator.lt),
    (bela.LessThan, operator.le),
    (bela.StrictGreaterThan, operator.gt),
    (bela.GreaterThan, operator.ge),
)
_CONSTANTS = {
    bela.pi: sage.pi,
    bela.E: sage.e,
    bela.I: sage.SR(sage.I),
    bela.GoldenRatio: sage.golden_ratio,
    bela.EulerGamma: sage.euler_gamma,
    bela.Catalan: sage.catalan,
    bela.nan: sage.SR(sage.NaN),
}
_INFINITIES = {
    bela.oo: sage.oo,
    -bela.oo: -sage.oo,
    bela.zoo: sage.unsigned_infinity,
}


def to_sage(obj):
    """The object of SageMath that means the same as `obj` of Bela.

    The reverse of `to_bela`. Assumptions of a symbol are not carried over: a
    variable of SageMath has those of the session.

    An object of SageMath stays as it is, also in a list.

    An object without a faithful counterpart raises `ConversionError`.
    """
    return Converter().convert(obj)


class Converter:
    """One conversion. `names` can be those of the conversion to Bela."""

    def __init__(self, names=None):
        self.names = names or Names()

    def convert(self, obj):
        refuse_sympy(obj)
        if isinstance(obj, Element):
            return obj
        if obj is True or obj is False:
            return obj
        if obj in (bela.true, bela.false) and isinstance(obj, bela.Basic):
            return bool(obj)
        if isinstance(obj, (list, tuple)):
            return type(obj)([self.convert(item) for item in obj])
        if isinstance(obj, bela.Tuple):
            return tuple(self.convert(item) for item in obj)
        if isinstance(obj, (dict, bela.Dict)):
            return {self.convert(k): self.convert(v) for k, v in obj.items()}
        if isinstance(obj, bela.MatrixBase):
            return self._matrix(obj)
        if isinstance(obj, bela.FiniteSet):
            return sage.Set([self.convert(item) for item in obj])
        if obj is bela.S.EmptySet:
            return sage.Set([])
        if isinstance(obj, bela.Lambda):
            return self._lambda(obj)
        if isinstance(obj, (int, float, complex)):
            obj = bela.sympify(obj)
        if not isinstance(obj, bela.Basic):
            raise ConversionError(f"no counterpart of {type(obj).__name__} in SageMath")
        if obj in _INFINITIES:
            return _INFINITIES[obj]
        if obj.is_Number and obj is not bela.nan:
            return _number(obj)
        return self.build(obj)

    def build(self, obj):
        """An expression; SageMath refuses some that Bela allows."""
        # So that the polynomials of roots use none of these.
        for symbol in sorted(obj.free_symbols, key=str):
            self.names.variable(symbol)
        try:
            return self.expression(evaluable(obj))
        except (ConversionError, RecursionError):
            raise
        except (
            TypeError,
            ValueError,
            RuntimeError,
            NotImplementedError,
            ArithmeticError,
        ) as error:
            raise ConversionError(f"SageMath does not accept {obj}: {error}") from error

    def expression(self, obj):
        """An element of the symbolic ring."""
        if obj.is_Symbol:
            return self.names.variable(obj)
        if obj in _CONSTANTS:
            return _CONSTANTS[obj]
        if obj in _INFINITIES:
            return sage.SR(_INFINITIES[obj])
        if obj.is_Number:
            return sage.SR(_number(obj))
        if obj.is_Add:
            return sum(map(self.expression, obj.args), sage.SR(0))
        if obj.is_Mul:
            return sage.prod([self.expression(a) for a in obj.args], sage.SR(1))
        if obj.is_Pow:
            base, exponent = obj.args
            return self.expression(base) ** self.expression(exponent)
        for relation, compare in _RELATIONS:
            if isinstance(obj, relation):
                return compare(*(self.expression(a) for a in obj.args))
        if isinstance(obj, bela.core.function.AppliedUndef):
            function = self.names.function_back(obj.func.__name__)
            return function(*[self.expression(a) for a in obj.args])
        if isinstance(obj, _FACTORIAL_POWERS):
            obj = _at_whole_steps(obj)
            if obj.is_Mul:
                return self.expression(obj)
        function = TO_SAGE.get(obj.func)
        if function is not None:
            return sage.SR(function(*self._arguments(obj)))
        for kind, convert in _SPECIAL:
            if isinstance(obj, kind):
                return convert(self, obj)
        raise ConversionError(
            f"{obj.func.__name__} of Bela has no checked counterpart in SageMath"
        )

    def _arguments(self, obj):
        if isinstance(obj, bela.hyper):
            upper, lower, argument = obj.args
            return [
                [self.expression(a) for a in upper],
                [self.expression(b) for b in lower],
                self.expression(argument),
            ]
        if isinstance(obj, bela.Heaviside) and obj.args[1] is bela.S.Half:
            return [self.expression(obj.args[0])]
        return [self.expression(a) for a in obj.args]

    def _matrix(self, obj):
        entries = list(obj)
        if all(entry.is_Integer for entry in entries):
            ring = sage.ZZ
        elif all(entry.is_Rational for entry in entries):
            ring = sage.QQ
        else:
            ring = sage.SR
        converted = [self.convert(entry) for entry in entries]
        return sage.matrix(ring, obj.rows, obj.cols, converted)

    def _lambda(self, obj):
        if not obj.signature or not all(s.is_Symbol for s in obj.signature):
            raise ConversionError("only a function of variables has a counterpart")
        variables = [self.names.variable(s) for s in obj.signature]
        return self.build(obj.expr).function(*variables)

    # Unevaluated operations.

    def _bound(self, obj, limit, body):
        """The bound variable, its bounds, and `body` with a safe variable.

        SageMath does not tell the bound variable from one of the same name in
        the bounds, so such a variable gets a new name.
        """
        symbol, *bounds = limit
        if any(symbol in bound.free_symbols for bound in bounds):
            fresh = bela.Dummy(symbol.name, **symbol.assumptions0)
            symbol, body = fresh, body.xreplace({symbol: fresh})
        return self.expression(symbol), [self.expression(b) for b in bounds], body

    def _nested(self, obj, hold, counts):
        body, *limits = obj.args
        converted = None
        for limit in limits:
            if len(limit) not in counts:
                raise ConversionError(f"no counterpart of {obj} in SageMath")
            if converted is None:
                variable, bounds, body = self._bound(obj, limit, body)
                converted = self.expression(body)
            else:
                if any(limit[0] in bound.free_symbols for bound in limit[1:]):
                    raise ConversionError(f"no counterpart of {obj} in SageMath")
                variable = self.expression(limit[0])
                bounds = [self.expression(b) for b in limit[1:]]
            converted = hold(converted, variable, *bounds, hold=True)
        return converted

    def _integral(self, obj):
        return self._nested(obj, sage.integrate, (1, 3))

    def _sum(self, obj):
        return self._nested(obj, sage.sum, (3,))

    def _product(self, obj):
        return self._nested(obj, sage.product, (3,))

    def _limit(self, obj):
        body, symbol, point, direction = obj.args
        variable, [point], body = self._bound(obj, (symbol, point), body)
        word = {"+": ["plus"], "-": ["minus"], "+-": []}[str(direction)]
        return symbolic_limit(
            self.expression(body), variable, point, *map(sage.SR.var, word)
        )

    def _laplace(self, obj):
        return unevaluated(LAPLACE, *(self.expression(a) for a in obj.args))

    def _inverse_laplace(self, obj):
        *arguments, plane = obj.args
        if bela.InverseLaplaceTransform(*arguments, None) != obj:
            raise ConversionError(f"SageMath has no half-plane {plane} in a transform")
        return unevaluated(INVERSE_LAPLACE, *(self.expression(a) for a in arguments))

    def _derivative(self, obj):
        # SageMath differentiates at once. That is right for these only.
        body, *steps = obj.args
        if body.has(*_NOT_SMOOTH):
            raise ConversionError(f"no counterpart of {obj} in SageMath")
        converted = self.expression(body)
        for symbol, count in steps:
            if not (symbol.is_Symbol and count.is_Integer):
                raise ConversionError(f"no counterpart of {obj} in SageMath")
            converted = converted.derivative(self.expression(symbol), int(count))
        return converted

    def _subs(self, obj):
        body, symbols, points = obj.args
        fresh = [bela.Dummy(s.name.strip("_") or "x") for s in symbols]
        body = body.xreplace(dict(zip(symbols, fresh, strict=True)))
        if body.has(bela.Piecewise):
            raise ConversionError(f"no counterpart of {obj} in SageMath")
        return self.expression(body).subs(
            {
                self.expression(s): self.expression(p)
                for s, p in zip(fresh, points, strict=True)
            }
        )

    # Case distinctions.

    def _piecewise(self, obj):
        # Each "and" repeats the clauses that follow it.
        if sum(len(c.args) - 1 for c in obj.atoms(bela.And)) > 12:
            raise ConversionError("a case distinction with too many conditions")
        clauses = [(True, sage.SR(sage.NaN))]
        for value, condition in reversed(obj.args):
            clauses = self._clause(condition, self.expression(value), clauses)
        return sage.cases(clauses)

    def _clause(self, condition, value, rest):
        """Clauses that give `value` under the condition, and `rest` otherwise.

        SageMath allows only single relations as conditions.
        """
        if condition is bela.true:
            return [(True, value)]
        if condition is bela.false:
            return rest
        if isinstance(condition, bela.Or):
            for part in reversed(condition.args):
                rest = self._clause(part, value, rest)
            return rest
        if isinstance(condition, bela.And):
            first, *others = condition.args
            inner = self._clause(bela.And(*others), value, rest)
            return self._clause(first, sage.cases(inner), rest)
        if isinstance(condition, bela.Not):
            return self._clause(condition.args[0], sage.cases(rest), [(True, value)])
        if not isinstance(condition, bela.core.relational.Relational):
            raise ConversionError(f"no counterpart of the condition {condition}")
        return [(self.expression(condition), value), *rest]

    # Roots of polynomials.

    def _root(self, obj):
        variable = self.names.unused(obj.poly.gen)
        coefficients = [_number(c) for c in obj.poly.all_coeffs()]
        polynomial = sum(
            sage.SR(c) * variable**i for i, c in enumerate(reversed(coefficients))
        )
        return sage.complex_root_of(polynomial, int(obj.index))

    def _root_sum(self, obj):
        polynomial, function = obj.poly, obj.fun
        if not all(c.is_Rational for c in polynomial.all_coeffs()):
            raise ConversionError("the roots of a polynomial with parameters")
        [symbol] = function.variables
        return sum(
            self.expression(
                function.expr.xreplace({symbol: bela.CRootOf(polynomial, i)})
            )
            for i in range(polynomial.degree())
        )

    def _order(self, obj):
        body, *limits = obj.args
        if len(limits) != 1 or limits[0][1] != 0:
            raise ConversionError("Order is converted only at 0")
        return self.expression(body).Order()


_NOT_SMOOTH = (
    *(bela.Integral, bela.Sum, bela.Product, bela.Limit, bela.Subs, bela.Piecewise),
    *(bela.Abs, bela.sign, bela.arg, bela.re, bela.im, bela.conjugate),
    *(bela.floor, bela.ceiling, bela.frac, bela.Max, bela.Min),
    *(bela.Heaviside, bela.DiracDelta, bela.KroneckerDelta, bela.CRootOf),
)
_SPECIAL = (
    (bela.Integral, Converter._integral),
    (bela.Sum, Converter._sum),
    (bela.Product, Converter._product),
    (bela.Limit, Converter._limit),
    (bela.LaplaceTransform, Converter._laplace),
    (bela.InverseLaplaceTransform, Converter._inverse_laplace),
    (bela.Derivative, Converter._derivative),
    (bela.Subs, Converter._subs),
    (bela.Piecewise, Converter._piecewise),
    (bela.CRootOf, Converter._root),
    (bela.RootSum, Converter._root_sum),
    (bela.Order, Converter._order),
)


_FACTORIAL_POWERS = (bela.RisingFactorial, bela.FallingFactorial)


def _at_whole_steps(obj):
    """Write `RisingFactorial(-2, n)` with `FallingFactorial(2, n)`, and reverse.

    SageMath writes them with gamma, which has a pole there: it would answer 0
    for every n, although the first values are others.
    """
    rising, falling = _FACTORIAL_POWERS
    base, count = obj.args
    is_rising = isinstance(obj, rising)
    if (
        not base.is_Integer
        or base > 0
        or count.is_Number
        or (base == 0 and not is_rising)
    ):
        return obj
    if not count.is_integer:
        raise ConversionError(f"{obj} jumps if {count} is not known to be an integer")
    other = falling if is_rising else rising
    return bela.Mul(bela.S.NegativeOne**count, other(-base, count), evaluate=False)


def _number(obj):
    if obj.is_Integer:
        return sage.ZZ(int(obj))
    if obj.is_Rational:
        return sage.QQ((int(obj.p), int(obj.q)))
    if obj.is_Float:
        sign, mantissa, exponent, _ = obj._mpf_
        field = sage.RealField(int(obj._prec))
        exact = sage.ZZ(int(mantissa)) * sage.QQ(2) ** int(exponent)
        return field(-exact if sign else exact)
    raise ConversionError(f"no counterpart of the number {obj} in SageMath")
