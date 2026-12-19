"""Laplace helpers retain function-class identity across both adapters."""

import inspect

import pytest
import sympy
from sympy_bela.sympy import Function, LaplaceTransform, Symbol
from sympy_bela.sympy.integrals.laplace import laplace_correspondence, laplace_initial_conds


def test_distinct_same_named_heads():
    t, s = Symbol("t"), Symbol("s")
    f = Function("same", positive=True)
    other = Function("same", negative=True)
    target = Function("target")
    expr = LaplaceTransform(f(t), t, s)

    assert laplace_correspondence(expr, {other: target}) == expr
    assert laplace_correspondence(expr, {f: target}) == target(s)


@pytest.mark.parametrize("fn", [laplace_correspondence, laplace_initial_conds])
def test_exact_positional_only_signature(fn):
    reference = getattr(sympy, fn.__name__)
    assert inspect.signature(fn) == inspect.signature(reference)
    with pytest.raises(TypeError):
        fn(f=Symbol("x"), fdict={})
