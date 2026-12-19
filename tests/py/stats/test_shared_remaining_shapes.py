"""Runtime data boundaries of domain and marginal shared methods."""

import importlib

import pytest
from compat_imports import import_compat


@pytest.mark.parametrize("library", ["sympy", "sympy_bela"])
@pytest.mark.parametrize(
    "owner",
    [
        "SingleContinuousDomain",
        "ProductContinuousDomain",
        "ConditionalContinuousDomain",
    ],
)
def test_empty_domain_variables_preserve_original_object(library, owner):
    s = import_compat(library)
    crv = importlib.import_module(library + ".stats.crv")
    x, y = s.symbols("x y")
    d = crv.SingleContinuousDomain(x, s.Interval(0, 1))
    if owner == "ProductContinuousDomain":
        d = crv.ProductContinuousDomain(
            d, crv.SingleContinuousDomain(y, s.Interval(1, 2))
        )
    elif owner == "ConditionalContinuousDomain":
        d = crv.ConditionalContinuousDomain(d, x > s.Rational(1, 2))
    value = object()
    assert d.compute_expectation(value, []) is value
