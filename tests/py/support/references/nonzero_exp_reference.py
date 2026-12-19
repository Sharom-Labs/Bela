"""Scoped default-list reference version of the adopted scalar-exp guard."""

from contextlib import contextmanager
from unittest.mock import patch

import sympy as S


def eligible_scalar_exp(expression, symbol, flags):
    # This helper deliberately handles only the ordinary checked list API.
    # Other return modes and all unsupported contracts go to the old solver.
    return (
        isinstance(expression, S.Expr)
        and expression.func is S.exp
        and type(symbol) is S.Symbol
        and expression.has(symbol)
        and expression.is_commutative is True
        and flags.get("check", True)
        and not flags.get("set", False)
        and not flags.get("dict", False)
        and not expression.has(S.oo, -S.oo, S.zoo, S.nan, S.AccumBounds)
        and all(s.is_finite is not False for s in expression.free_symbols)
    )


@contextmanager
def reference_scalar_exp_guard():
    """Apply only the existing exp(z)!=0 rule, never catch a solver error."""
    original = S.solve
    hits = []

    def guarded(expression, *symbols, **flags):
        if len(symbols) == 1 and eligible_scalar_exp(expression, symbols[0], flags):
            hits.append(expression)
            # exp(z)*exp(-z)=1 wherever z is finite; undefined exponent
            # points are not roots. Do not evaluate a held special function
            # to invent either a finite exponent value or a root.
            return []
        return original(expression, *symbols, **flags)

    with patch.object(S, "solve", guarded):
        yield hits
