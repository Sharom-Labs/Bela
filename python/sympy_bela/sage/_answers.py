"""From a result of Bela to the answer of a call with `algorithm="bela"`."""

import sage.all as sage

from sympy_bela import sympy as bela
from sympy_bela.sage import _to_sage
from sympy_bela.sage._conditions import Conditions
from sympy_bela.sage._errors import ConversionError
from sympy_bela.sage._evaluable import evaluable
from sympy_bela.sage._symbols import Assumptions

_POLAR = (bela.exp_polar, bela.polar_lift)


def answer(names, result, hold, number=None):
    """The result in SageMath, or `hold()` if SageMath cannot write it.

    `number` is the unevaluated operation. Its numeric value decides about a
    result whose branch has to be checked.
    """
    try:
        result = _without_polar(result, number)
        result = Conditions(Assumptions(), names).within(result)
        result = evaluable(result, symbolic=True)
        return sage.SR(_to_sage.Converter(names).convert(result))
    except ConversionError:
        return hold()


def _without_polar(result, number):
    """Write numbers on other sheets of the logarithm as usual numbers.

    That may change the branch of a function, so only a result that agrees
    with a second computation is taken.
    """
    if not result.has(*_POLAR):
        return result
    plain = bela.unpolarify(result)
    plain = plain.replace(bela.exp_polar, bela.exp)
    plain = plain.replace(bela.polar_lift, lambda z: z)
    if not plain.has(*_POLAR) and number is not None and plain.is_number:
        try:
            found, wanted = complex(plain.evalf(20)), complex(number.evalf(20))
        except (TypeError, ValueError, NotImplementedError, ArithmeticError):
            found, wanted = 0.0, float("nan")
        if abs(found - wanted) <= 1e-10 * max(1, abs(wanted)):
            return plain
    raise ConversionError("a number on another sheet of the logarithm")
