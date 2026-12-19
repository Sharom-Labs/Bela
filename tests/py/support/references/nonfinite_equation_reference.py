"""Scoped Source rule for scalar equations with exposed infinite addends."""

import importlib
import re
from contextlib import contextmanager
from unittest.mock import patch

import sympy as S


def exposed_nonfinite(expression):
    illegal = {S.nan, S.zoo, S.oo, -S.oo}

    def term(value):
        return value in illegal or (
            value.is_Mul and any(factor in illegal for factor in value.args)
        )

    return term(expression) or (
        expression.is_Add and any(term(value) for value in expression.args)
    )


def no_finite_zero(expression, domain):
    # Do not look under inverse powers, function calls or branch conditions.
    # An infinite scalar term plus a finite scalar cannot be zero; any
    # remaining nonfinite operation is undefined, not a finite cancellation.
    return (
        expression.is_commutative is True
        and not expression.has(S.AccumBounds)
        and domain.is_subset(S.S.Complexes) is True
        and exposed_nonfinite(expression)
    )


@contextmanager
def reference_nonfinite_equation():
    module = importlib.import_module("sympy.solvers.solveset")
    original = module._solveset
    hits = []

    def corrected(expression, symbol, domain, _check=False):
        if no_finite_zero(expression, domain):
            # Authenticate the complete guard input without resetting the
            # public Dummy counter or confusing metadata with mathematics.
            hits.append(
                re.sub(r"dummy_index=-?\d+", "dummy_index=N", S.srepr(expression))
            )
            return S.S.EmptySet
        return original(expression, symbol, domain, _check)

    with patch.object(module, "_solveset", corrected):
        yield hits
