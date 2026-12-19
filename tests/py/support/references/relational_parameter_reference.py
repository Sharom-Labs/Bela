"""Scoped reference for the existing #30589 parameter-domain safety rule."""

import importlib
import inspect
import textwrap
from contextlib import contextmanager
from types import CodeType, FunctionType
from unittest.mock import patch

import sympy as S


def parameter_zero(difference, kwargs, hits=None):
    if difference.is_number or difference.has(S.AccumBounds):
        return difference.equals(0)
    if hits is not None:
        hits.append(difference)
    return difference.simplify(**kwargs).is_zero


@contextmanager
def reference_relational_parameter_safety():
    """Avoid random zero proofs at invalid symbolic parameter values."""
    module = importlib.import_module("sympy.core.relational")
    hits = []

    def safe_zero(difference, kwargs):
        return parameter_zero(difference, kwargs, hits)

    source = inspect.getsource(module.Relational._eval_simplify)
    needle = "elif dif.equals(0):  # XXX this is expensive"
    assert source.count(needle) == 1, "reference relational implementation drifted"
    namespace = {**module.__dict__, "safe_zero": safe_zero}
    compiled = compile(
        textwrap.dedent(source.replace(needle, "elif safe_zero(dif, kwargs):")),
        "<adopted-relational-parameter-safety>",
        "exec",
    )
    # Extract only the one checked function; do not execute module-level code.
    functions = [
        code
        for code in compiled.co_consts
        if isinstance(code, CodeType) and code.co_name == "_eval_simplify"
    ]
    assert len(functions) == 1
    replacement = FunctionType(functions[0], namespace, "_eval_simplify")
    with patch.object(module.Relational, "_eval_simplify", replacement):
        yield hits
