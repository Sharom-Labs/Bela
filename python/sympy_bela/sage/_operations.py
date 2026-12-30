"""Integrals, limits, sums, and products with `algorithm="bela"`."""

import sage.all as sage
from sage.functions.other import symbolic_limit

from sympy_bela import sympy as bela
from sympy_bela.sage import _to_bela, _to_sage
from sympy_bela.sage._errors import ConversionError
from sympy_bela.sage._symbols import Assumptions, Names, is_expression, is_variable

# What Bela raises for something that it cannot compute.
UNSOLVED = (NotImplementedError, ValueError, TypeError, ArithmeticError)
_NO_NUMBERS = (bela.AccumBounds, bela.oo, -bela.oo, bela.zoo, bela.nan)
_FROM_ABOVE = ("plus", "+", "right", "above")
_FROM_BELOW = ("minus", "-", "left", "below")


def symbolic(obj):
    _to_bela.refuse_symbolic(obj)
    return obj if is_expression(obj) else sage.SR(obj)


def variable_named(obj):
    """The variable that an argument names, else `TypeError`."""
    if isinstance(obj, str):
        obj = sage.SR.var(obj)
    if not is_variable(obj):
        raise TypeError(f"{obj} is not a variable")
    return obj


def on_values(function):
    """Apply to the values of a callable function and make that callable."""

    def wrapper(expression, *args, **options):
        expression = symbolic(expression)
        if hasattr(expression.parent(), "arguments"):
            result = function(sage.SR(expression), *args, **options)
            return result.function(*expression.arguments())
        return function(expression, *args, **options)

    return wrapper


def _has_no_value(result):
    """Whether a result only says between which numbers something moves."""
    return isinstance(result, bela.Basic) and result.has(bela.AccumBounds)


def integrate(expression, v, a=None, b=None):
    """The integrator that SageMath calls: `v` is a variable."""
    names = Names(Assumptions().facts)
    converter = _to_bela.Converter(names=names)
    integrand, symbol = converter.convert(expression), names.symbol(v)
    limits = (
        (symbol,) if a is None else (symbol, converter.convert(a), converter.convert(b))
    )
    try:
        result = bela.integrate(integrand, limits)
        if _has_no_value(result):
            result = bela.Integral(integrand, limits)
    except UNSOLVED:
        result = bela.Integral(integrand, limits)
    if result == bela.Integral(integrand, limits):
        bounds = () if a is None else (a, b)
        return sage.integrate(expression, v, *bounds, hold=True)
    return sage.SR(_to_sage.Converter(names).convert(result))


@on_values
def _limit(expression, variable, point, direction):
    names = Names(Assumptions().facts)
    converter = _to_bela.Converter(names=names)
    body, target = converter.convert(expression), converter.convert(point)
    symbol = names.symbol(variable)

    def one_sided(side):
        try:
            result = bela.limit(body, symbol, target, side)
        except UNSOLVED:
            return None
        return None if result.has(bela.Limit) else result

    def value():
        if direction:
            return _limit_value(one_sided(direction), names)
        if target.is_infinite:
            return _limit_value(one_sided("+-"), names)
        above, below = one_sided("+"), one_sided("-")
        if above is None or below is None:
            return None
        if above != below and not _equal(above, below):
            return _different(above, below)
        return _limit_value(above, names)

    result = value()
    if result is None:
        side = {"+": ["plus"], "-": ["minus"], None: []}[direction]
        return symbolic_limit(expression, variable, point, *map(sage.SR.var, side))
    return sage.SR(result)


def _equal(a, b):
    if a.has(*_NO_NUMBERS) or b.has(*_NO_NUMBERS):
        return False
    return bool(bela.simplify(a - b).is_zero)


def _infinite(value):
    """Whether the absolute value is infinite, also for `oo*sign(a)`."""
    if value.has(bela.AccumBounds, bela.nan):
        return False
    return bool(value.is_infinite) or (
        value.is_Mul and any(f.is_infinite for f in value.args)
    )


def _different(above, below):
    """The two-sided limit if both one-sided limits exist and differ."""
    moves = any(isinstance(side, bela.AccumBounds) for side in (above, below))
    if moves and _bounded(above) and _bounded(below):
        return sage.SR.var("ind")
    if any(side.has(bela.AccumBounds, bela.nan) for side in (above, below)):
        return None
    if _infinite(above) and _infinite(below):
        return sage.SR(sage.unsigned_infinity)
    return sage.SR.var("und")


def _bounded(value):
    if isinstance(value, bela.AccumBounds):
        return bool(value.min.is_finite and value.max.is_finite)
    return value.is_finite is not False and not value.has(*_NO_NUMBERS)


def _limit_value(value, names):
    if value is None or value is bela.nan:
        return None
    if isinstance(value, bela.AccumBounds):
        return sage.SR.var("ind") if _bounded(value) else None
    if value.has(bela.AccumBounds):
        return None
    if value.has(bela.oo, -bela.oo, bela.zoo) and value not in (
        bela.oo,
        -bela.oo,
        bela.zoo,
    ):
        # Such as oo*sign(a), which SageMath cannot write.
        return None
    return _to_sage.Converter(names).convert(value)


def limit(ex, *args, dir=None, taylor=False, algorithm=None, **kwargs):
    if taylor:
        raise ValueError('taylor=True does not work with algorithm="bela"')
    if dir is not None and dir not in _FROM_ABOVE + _FROM_BELOW:
        raise ValueError(
            f"dir is one of {', '.join(_FROM_ABOVE + _FROM_BELOW)}, or left out"
        )
    if args and kwargs:
        raise ValueError("give the variable and the point in one way, not in both")
    if len(args) == 2:
        variable, point = args
    elif len(kwargs) == 1 and not args:
        [(name, point)] = kwargs.items()
        variable = sage.SR.var(name)
    else:
        raise ValueError("a limit needs one variable and the point that it approaches")
    side = None if dir is None else "+" if dir in _FROM_ABOVE else "-"
    return _limit(ex, variable_named(variable), symbolic(point), side)


def _last_step(start, end):
    """The last value of the variable, or `None` if there is no value.

    Bela continues the formula of a sum or a product to endpoints that are no
    whole number of steps apart, or in the wrong order. SageMath takes the
    terms that are there.
    """
    if start == bela.oo or end == -bela.oo:
        return None
    if start.is_infinite or end.is_infinite:
        return end
    distance = bela.simplify(end - start)
    if not distance.is_number:
        return end
    if not distance.is_real:
        raise ValueError("the endpoints of a sum or product are a real distance apart")
    steps = bela.floor(distance)
    if steps < 0:
        return None
    return end if steps == distance else start + steps


def _over_steps(evaluate, unevaluated, hold, empty):
    """A sum or a product, for a variable that goes in whole steps."""

    def operation(expression, v, a, b, only_hold):
        expression, a, b = (sage.SR(symbolic(e)) for e in (expression, a, b))
        v = variable_named(v)
        if v in a.variables() + b.variables():
            raise ValueError(f"an endpoint contains the variable {v}")
        if only_hold:
            return hold(expression, v, a, b, hold=True)
        names = Names(Assumptions().facts)
        symbol = names.symbol(v, {"integer": True})
        for end in (a, b):
            if is_variable(end):
                names.symbol(end, {"integer": True})
        converter = _to_bela.Converter(names=names)
        term = converter.convert(expression)
        start, end = converter.convert(a), converter.convert(b)
        end = _last_step(start, end)
        if end is None:
            return sage.SR(empty)
        limits = (symbol, start, end)
        try:
            result = evaluate(term, limits)
        except UNSOLVED:
            result = bela.nan
        if (
            _has_no_value(result)
            or result is bela.nan
            or result == unevaluated(term, limits)
        ):
            return hold(expression, v, a, b, hold=True)
        try:
            return sage.SR(_to_sage.Converter(names).convert(result))
        except ConversionError:
            if result.has(bela.oo, -bela.oo, bela.zoo):
                # Such as a*oo, which SageMath cannot write.
                return hold(expression, v, a, b, hold=True)
            raise

    return operation


_sum = _over_steps(bela.summation, bela.Sum, sage.sum, 0)
_product = _over_steps(bela.product, bela.Product, sage.product, 1)


def symbolic_sum(expression, v, a, b, algorithm=None, hold=False):
    return _sum(expression, v, a, b, hold)


def symbolic_product(expression, v, a, b, algorithm=None, hold=False):
    return _product(expression, v, a, b, hold)
