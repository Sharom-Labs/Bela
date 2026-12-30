"""Integrals, limits, sums, and products with `algorithm="bela"`."""

import operator

import sage.all as sage
from sage.functions.other import symbolic_limit

from sympy_bela import sympy as bela
from sympy_bela.sage import _to_bela, _to_sage
from sympy_bela.sage._answers import answer
from sympy_bela.sage._errors import NotAVariable
from sympy_bela.sage._symbols import Assumptions, Names, is_expression, is_variable

# What Bela raises for something that it cannot compute.
UNSOLVED = (NotImplementedError, ValueError, TypeError, ArithmeticError)
_NO_NUMBERS = (bela.AccumBounds, bela.oo, -bela.oo, bela.zoo, bela.nan)
_FROM_ABOVE = ("plus", "+", "right", "above")
_FROM_BELOW = ("minus", "-", "left", "below")


def of_sagemath(obj):
    """An argument of a call, which can be an object of Bela, too."""
    if _to_bela.is_of_bela(obj):
        return _to_sage.to_sage(obj)
    _to_bela.refuse_sympy(obj)
    return obj


def symbolic(obj):
    obj = of_sagemath(obj)
    return obj if is_expression(obj) else sage.SR(obj)


def variable_named(obj):
    """The variable that an argument names, else `NotAVariable`."""
    if isinstance(obj, str):
        obj = sage.SR.var(obj)
    obj = of_sagemath(obj)
    if not is_variable(obj):
        raise NotAVariable(f"{obj} is not a variable")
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
    """The integrator that SageMath calls."""
    if v is None:
        raise NotAVariable("name the variable of integration: integrate(f, x)")
    v = variable_named(v)
    ends = () if a is None else (a, b)
    if not ends and _is_equation(expression):
        return integrate(expression.lhs(), v) == integrate(expression.rhs(), v)

    def hold():
        return sage.integrate(expression, v, *ends, hold=True)

    names = Names(Assumptions().facts)
    integrand, limits = _to_bela.Converter(names=names).integral(expression, v, *ends)
    unevaluated = bela.Integral(integrand, limits)
    try:
        result = bela.integrate(integrand, limits)
    except UNSOLVED:
        return hold()
    if _has_no_value(result) or result == unevaluated:
        return hold()
    return answer(names, result, hold, unevaluated if ends else None)


def _is_equation(expression):
    return is_expression(expression) and expression.operator() is operator.eq


@on_values
def _limit(expression, variable, point, direction, only_hold):
    def hold():
        side = {"+": ["plus"], "-": ["minus"], None: []}[direction]
        return symbolic_limit(expression, variable, point, *map(sage.SR.var, side))

    if only_hold:
        return hold()
    names = Names(Assumptions().facts)
    converter = _to_bela.Converter(names=names)
    target = converter.convert(point)
    body, symbol = converter.approach(expression, variable, target)

    def one_sided(side):
        try:
            result = bela.limit(body, symbol, target, side)
        except UNSOLVED:
            return None
        return None if result.has(bela.Limit) else result

    def value():
        if direction:
            return one_sided(direction)
        if target.is_infinite:
            return one_sided("+-")
        above, below = one_sided("+"), one_sided("-")
        if above is None or below is None:
            return None
        if above != below and not _equal(above, below):
            return _different(above, below)
        return above

    result = value()
    if isinstance(result, bela.Basic):
        result = _limit_value(result, names, hold)
    return hold() if result is None else sage.SR(result)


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


def _limit_value(value, names, hold):
    if value is bela.nan:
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
    return answer(names, value, hold)


def limit(ex, *args, dir=None, taylor=False, algorithm=None, **kwargs):
    if taylor:
        raise ValueError('taylor=True does not work with algorithm="bela"')
    if dir is not None and dir not in _FROM_ABOVE + _FROM_BELOW:
        raise ValueError(
            f"dir is one of {', '.join(_FROM_ABOVE + _FROM_BELOW)}, or left out"
        )
    # A variable could have this name, too.
    only_hold = len(args) + len(kwargs) != 1 and kwargs.pop("hold", False)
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
    return _limit(ex, variable_named(variable), symbolic(point), side, only_hold)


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

        def held():
            return hold(expression, v, a, b, hold=True)

        if only_hold:
            return held()
        names = Names(Assumptions().facts)
        for end in (a, b):
            if is_variable(end):
                names.symbol(end, {"integer": True})
        converter = _to_bela.Converter(names=names)
        term, (symbol, start, end) = converter.steps(expression, v, a, b)
        end = _last_step(start, end)
        if end is None:
            return sage.SR(empty)
        limits = (symbol, start, end)
        try:
            result = evaluate(term, limits)
        except UNSOLVED:
            return held()
        written = unevaluated(term, limits)
        if _has_no_value(result) or result is bela.nan or result == written:
            return held()
        return answer(names, result, held, written)

    return operation


_sum = _over_steps(bela.summation, bela.Sum, sage.sum, 0)
_product = _over_steps(bela.product, bela.Product, sage.product, 1)


def symbolic_sum(expression, v, a, b, algorithm=None, hold=False):
    return _sum(expression, v, a, b, hold)


def symbolic_product(expression, v, a, b, algorithm=None, hold=False):
    return _product(expression, v, a, b, hold)
