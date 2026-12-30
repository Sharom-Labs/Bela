"""Laplace transforms and their inverses with `algorithm="bela"`."""

from functools import partial

from sympy_bela import sympy as bela
from sympy_bela.sage import _to_bela
from sympy_bela.sage._answers import answer
from sympy_bela.sage._operations import (
    UNSOLVED,
    on_values,
    variable_named,
)
from sympy_bela.sage._symbols import Assumptions, Names
from sympy_bela.sage._unevaluated import INVERSE_LAPLACE, LAPLACE
from sympy_bela.sage._unevaluated import unevaluated as written

_NO_VALUES = (bela.AccumBounds, bela.oo, -bela.oo, bela.zoo, bela.nan)


def _converted(expression, facts, old, new):
    """The expression in Bela, and the symbols of the two variables."""
    if old == new:
        raise ValueError("a transform needs two different variables")
    names = Names({**Assumptions().facts, **facts})
    source, target = names.symbol(old), names.symbol(new)
    converted = _to_bela.Converter(names=names).convert(expression)
    if target in converted.free_symbols:
        raise ValueError(f"the function to transform contains the new variable {new}")
    return names, converted, source, target


def _answer(names, result, condition, unevaluated, hold):
    """The result where its condition holds, otherwise unevaluated."""
    if result.has(*_NO_VALUES) or _is_partial(result):
        return hold()
    if condition is not bela.true:
        condition = bela.simplify(condition)
    if condition is bela.false:
        return hold()
    if condition is not bela.true:
        result = bela.Piecewise((result, condition), (unevaluated, True))
    return answer(names, result, hold)


def _is_partial(result):
    """Whether a part of a known function is left, as in `(1 - cos(t))/t`.

    The transforms of the parts need not exist where that of the whole does.
    """
    rest = result.atoms(bela.LaplaceTransform, bela.InverseLaplaceTransform)
    unknown = bela.core.function.AppliedUndef
    return any(not part.args[0].has(unknown) for part in rest)


@on_values
def _laplace(expression, t, s):
    hold = partial(written, LAPLACE, expression, t, s)
    # Not positive: a Dirac delta at 0 counts in full.
    names, body, time, frequency = _converted(
        expression, {str(t): {"nonnegative": True}}, t, s
    )
    unevaluated = bela.LaplaceTransform(body, time, frequency)
    try:
        found = bela.laplace_transform(body, time, frequency, noconds=False)
    except UNSOLVED:
        return hold()
    if not isinstance(found, (tuple, bela.Tuple)):
        return hold()
    # The half-plane of convergence is left out, as SageMath does it.
    result, _, condition = found
    if result == unevaluated or frequency in condition.free_symbols:
        return hold()
    return _answer(names, result, condition, unevaluated, hold)


def laplace(ex, t, s, algorithm=None):
    return _laplace(ex, variable_named(t), variable_named(s))


@on_values
def _inverse_laplace(expression, s, t):
    hold = partial(written, INVERSE_LAPLACE, expression, s, t)
    names, body, frequency, time = _converted(
        expression, {str(s): {}, str(t): {"real": True}}, s, t
    )
    # Powers with the same base become one, so that Bela sees its exponent.
    body = bela.powsimp(body, combine="exp")
    unevaluated = bela.InverseLaplaceTransform(body, frequency, time, None)
    try:
        found = bela.inverse_laplace_transform(body, frequency, time, noconds=False)
    except UNSOLVED:
        return hold()
    if not isinstance(found, (tuple, bela.Tuple)):
        return hold()
    result, condition = found
    if result == unevaluated or time in condition.free_symbols:
        return hold()
    if not _is_complete(result, body, time):
        return hold()
    return _answer(names, _after_zero(result, time), condition, unevaluated, hold)


def _is_complete(result, body, time):
    """Whether nothing that belongs to the start at 0 is missing."""
    if result == 0 and body != 0:
        return False
    rest = result.atoms(bela.InverseLaplaceTransform)
    if any(part.args[2] != time for part in rest):
        return False
    # The derivative of an unknown function leaves out its jump at 0.
    if any(d.has(bela.InverseLaplaceTransform) for d in result.atoms(bela.Derivative)):
        return False
    # This stands for the value at 0 of a power that may have none.
    if any(power.base == 0 for power in result.atoms(bela.Pow)):
        return False
    return _starts_at_zero(result.xreplace(dict.fromkeys(rest, bela.S.Zero)), time)


def _starts_at_zero(result, time):
    """Whether a function is 0 before 0.

    Bela also inverts some two-sided transforms, such as that of
    `exp(-exp(-t))`. They have no inverse in the sense of `laplace`.
    """
    before = result.xreplace({time: bela.Dummy("t", negative=True)})
    return before == 0 or bela.simplify(before) == 0


def _after_zero(result, time):
    """Leave out the steps that are 1 for every positive time."""
    after = {time: bela.Dummy("t", positive=True)}
    return result.xreplace(
        {
            step: bela.S.One
            for step in result.atoms(bela.Heaviside)
            if step.args[0].xreplace(after).is_positive
        }
    )


def inverse_laplace(ex, s, t, algorithm=None):
    return _inverse_laplace(ex, variable_named(s), variable_named(t))
