"""`simplify` with `algorithm="bela"`."""

import sage.all as sage
from sage.structure.element import Matrix, Vector

from sympy_bela import sympy as bela
from sympy_bela.sage import _to_bela, _to_sage
from sympy_bela.sage._operations import UNSOLVED, on_values
from sympy_bela.sage._symbols import Assumptions, Names, is_expression


@on_values
def _simplify(expression):
    names = Names(Assumptions().facts)
    converted = _to_bela.Converter(names=names).convert(expression)
    try:
        result = bela.simplify(converted)
    except UNSOLVED:
        return expression
    if result in (bela.true, bela.false):
        # A relation stays one, since `solve` reads 1 and 0 as equations.
        return sage.SR(0 if result else 1) == sage.SR(0)
    return sage.SR(_to_sage.Converter(names).convert(result))


def simplify_expression(expression, algorithm=None):
    """The method `simplify` of an expression."""
    return _simplify(expression)


def simplify(f, algorithm=None):
    """The function `simplify`, which leaves other objects as they are."""
    _to_bela.refuse_symbolic(f)
    if is_expression(f):
        return _simplify(f)
    if isinstance(f, (Matrix, Vector)) and f.base_ring() is sage.SR:
        return f.apply_map(_simplify)
    return f
