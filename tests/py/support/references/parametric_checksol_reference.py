"""Scoped Source checksol correction: positivity probes cannot change domains."""

import importlib
import inspect
from contextlib import contextmanager
from types import CodeType, FunctionType
from unittest.mock import patch

import sympy as S


@contextmanager
def reference_parametric_checksol():
    module = importlib.import_module("sympy.solvers.solvers")
    original = module.checksol
    hits = []

    def lost_domain(before, after, replacements):
        illegal = {S.nan, S.zoo, S.oo, -S.oo}
        lost = (
            bool(replacements)
            and not before.atoms() & illegal
            and bool(after.atoms() & illegal)
        )
        if not (lost and before.is_Pow):
            return False
        conditional_zero = before.base == 0 and before.exp.is_positive is not False
        if before.base.is_Pow and before.base.base == 0:
            inner, outer = before.base.exp, before.exp
            product = S.cancel(inner * outer)
            conditional_zero = (
                inner.is_positive is not False
                and outer.is_positive is not False
                and product.is_Rational
                and product.is_positive is True
            )
        if not conditional_zero:
            return False
        if lost:
            # Authenticate the heuristic's changed assumptions, not just an
            # exception class or an output count. No Native result is consulted.
            assert all(dummy.is_positive is True for dummy in replacements)
            assert set(replacements.values()) <= before.free_symbols
            hits.append(
                {
                    "before": S.srepr(before),
                    "after": S.srepr(after),
                    "parameters": sorted(str(value) for value in replacements.values()),
                }
            )
        return lost

    source = inspect.getsource(original)
    old = "                val, reps = posify(val)\n"
    assert source.count(old) == 1, "reference checksol implementation drifted"
    source = source.replace(
        old,
        "                before_probe = val\n"
        + old
        + "                if lost_domain(before_probe, val, reps):\n                    return None\n",
    )
    compiled = compile(source, "<domain-preserving-checksol>", "exec")
    functions = [
        value
        for value in compiled.co_consts
        if isinstance(value, CodeType) and value.co_name == original.__name__
    ]
    assert len(functions) == 1
    namespace = {**original.__globals__, "lost_domain": lost_domain}
    replacement = FunctionType(
        functions[0], namespace, original.__name__, original.__defaults__
    )
    with (
        patch.object(module, "checksol", replacement),
        patch.object(S, "checksol", replacement),
    ):
        yield hits
