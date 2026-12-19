"""Scoped reference for factorial gamma identities outside their finite domain."""

import importlib
from contextlib import ExitStack, contextmanager
from functools import wraps
from unittest.mock import patch

import sympy as S


def nonfinite_arithmetic(expr):
    if expr in (S.oo, -S.oo, S.zoo, S.nan):
        return True
    return isinstance(expr, (S.Add, S.Mul, S.Pow)) and any(
        nonfinite_arithmetic(arg) for arg in expr.args
    )


def unsafe_factorial(expr):
    return any(
        isinstance(node, (S.rf, S.ff)) and nonfinite_arithmetic(node.args[0])
        for node in S.preorder_traversal(expr)
    )


@contextmanager
def reference_factorial_gamma_domain():
    hits = []

    def guarded_rewrite(original):
        @wraps(original)
        def rewrite(self, x, k, piecewise=True, **kwargs):
            if nonfinite_arithmetic(x):
                hits.append(("rewrite", self))
                return self
            return original(self, x, k, piecewise=piecewise, **kwargs)

        return rewrite

    def guarded_normalizer(original):
        @wraps(original)
        def normalize(expr):
            if unsafe_factorial(expr):
                hits.append((original.__name__, expr))
                return expr
            return original(expr)

        return normalize

    with ExitStack() as stack:
        for cls in (S.rf, S.ff):
            stack.enter_context(
                patch.object(
                    cls,
                    "_eval_rewrite_as_gamma",
                    guarded_rewrite(cls._eval_rewrite_as_gamma),
                )
            )
        simplify_module = importlib.import_module("sympy.simplify.simplify")
        comb_module = importlib.import_module("sympy.simplify.combsimp")
        for name in ("combsimp", "gammasimp"):
            module = importlib.import_module(f"sympy.simplify.{name}")
            replacement = guarded_normalizer(getattr(module, name))
            for owner in (module, S, simplify_module, comb_module):
                if hasattr(owner, name):
                    stack.enter_context(patch.object(owner, name, replacement))
        yield hits
