"""Scoped source correction: a full real bound is not a complex universe."""

import importlib
import inspect
import textwrap
from contextlib import contextmanager
from types import CodeType, FunctionType
from unittest.mock import patch


@contextmanager
def reference_accumbounds_real_scalar():
    module = importlib.import_module("sympy.calculus.accumulationbounds")
    cls = module.AccumBounds
    hits = []

    def real_scalar(other):
        valid = isinstance(other, module.Expr) and other.is_extended_real is True
        if not valid:
            hits.append(other)
        return valid

    source = inspect.getsource(cls.__mul__)
    needle = "if self.args == (-oo, oo):"
    assert source.count(needle) == 1, "reference bounds implementation drifted"
    compiled = compile(
        textwrap.dedent(
            source.replace(needle, "if self.args == (-oo, oo) and real_scalar(other):")
        ),
        "<adopted-accumbounds-real-scalar>",
        "exec",
    )
    functions = [
        code
        for code in compiled.co_consts
        if isinstance(code, CodeType) and code.co_name == "__mul__"
    ]
    assert len(functions) == 1
    replacement = FunctionType(
        functions[0], {**module.__dict__, "real_scalar": real_scalar}, "__mul__"
    )
    replacement = module._sympifyit("other", NotImplemented)(replacement)
    with (
        patch.object(cls, "__mul__", replacement),
        patch.object(cls, "__rmul__", replacement),
    ):
        yield hits
