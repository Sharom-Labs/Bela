"""PR #28122: retain the existing engine's conservative zero-product fix."""

from itertools import permutations

import pytest
import sympy_bela.sympy as s
from sympy_bela.sympy.core.cache import clear_cache


@pytest.mark.parametrize(
    ("arguments", "expected"),
    [
        ("(0, x)", None),
        ("(x, 0)", None),
        ("(0, 1)", True),
        ("(0, 0)", True),
        ("(0, oo)", None),
        ("(0, -oo)", None),
        ("(0, zoo)", None),
        ("(0, x, x)", None),
        ("(x, 0, x)", None),
        ("(x, x, 0)", None),
        ("(x, x)", None),
        ("(1, x)", None),
    ],
)
def test_upstream_zero_product_regressions(arguments, expected):
    ns = {"x": s.Symbol("x"), "oo": s.oo, "zoo": s.zoo}
    assert s.Mul(*eval(arguments, ns), evaluate=False).is_zero is expected


@pytest.mark.parametrize(
    "assumption", ["finite", "real", "complex", "integer", "positive"]
)
def test_finite_symbolic_factor_makes_zero_product_zero(assumption):
    x = s.Symbol("x", **{assumption: True})
    assert s.Mul(0, x, evaluate=False).is_zero is True


@pytest.mark.parametrize(
    "order", list(permutations(["is_rational", "is_zero", "is_even"]))
)
def test_original_numeric_fuzz_case_is_query_order_independent(order):
    # docs/known-differences-index.md #5: the old denominator/parity shortcut could call
    # zero not even, and then infer it was nonzero. This finite factor makes
    # the exact product zero regardless of which fact is requested first.
    clear_cache()
    factor = (-s.cos(s.GoldenRatio)) ** -s.S.Half
    expr = s.Mul(0, factor, evaluate=False)
    assert [getattr(expr, name) for name in order] == [True, True, True]
