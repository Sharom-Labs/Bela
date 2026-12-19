"""Isolated reference audit of the already adopted #30589 safety subset.

This does not patch production or normalize an outcome. It prevents applying
finite-field subtraction/division to a literal scalar infinity in the reference
algorithm, preserving canonical orientation and its complexity-ratio choice.
"""

import inspect
import textwrap
from contextlib import contextmanager

from sympy import S
from sympy.calculus.accumulationbounds import AccumBounds
from sympy.core.cache import clear_cache
from sympy.core.relational import Relational


def has_nonfinite_scalar(expression):
    pending = [expression]
    while pending:
        value = pending.pop()
        # These endpoints belong to interval arithmetic, not scalar fields.
        if isinstance(value, AccumBounds):
            continue
        if value in (S.Infinity, S.NegativeInfinity, S.ComplexInfinity, S.NaN):
            return True
        pending.extend(value.args)
    return False


@contextmanager
def reference_safety_subset():
    original = Relational._eval_simplify
    source = textwrap.dedent(inspect.getsource(original))
    needle = "        dif = r.lhs - r.rhs\n        # replace dif"
    assert source.count(needle) == 1, (
        "review isolated reference patch after source drift"
    )
    replacement = """        if has_nonfinite_scalar(r.lhs) or has_nonfinite_scalar(r.rhs):
            canonical = r.canonical
            measure = kwargs['measure']
            return canonical if measure(canonical) < kwargs['ratio'] * measure(self) else self
        dif = r.lhs - r.rhs
        # replace dif"""
    namespace = dict(original.__globals__)
    namespace["has_nonfinite_scalar"] = has_nonfinite_scalar
    # Only the inspected installed reference function plus the fixed literal
    # guard above is compiled; no case text or external input is executed.
    exec(source.replace(needle, replacement), namespace)  # noqa: S102
    clear_cache()
    Relational._eval_simplify = namespace["_eval_simplify"]
    try:
        yield
    finally:
        Relational._eval_simplify = original
        clear_cache()
