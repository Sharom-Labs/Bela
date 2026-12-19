"""Exact signatures of the shared scalar series and simplification helpers."""

import importlib
import inspect

import pytest


@pytest.mark.parametrize(
    "path",
    [
        "series.kauers.finite_diff",
        "series.kauers.finite_diff_kauers",
        "series.acceleration.richardson",
        "series.acceleration.shanks",
        "series.approximants.approximants",
        "series.limitseq.difference_delta",
        "series.limitseq.limit_seq",
        "series.limitseq.dominant",
        "series.order.Order.contains",
        "series.order.Order.as_expr_variables",
        "series.formal.rational_algorithm",
        "series.formal.rational_independent",
        "series.formal.hyper_algorithm",
        "series.formal.rsolve_hypergeometric",
        "simplify.cse_opts.sub_pre",
        "simplify.cse_opts.sub_post",
        "simplify.radsimp.numer_expand",
        "simplify.radsimp.denom_expand",
        "simplify.radsimp.fraction_expand",
        "simplify.sqrtdenest.sqrt_depth",
        "simplify.sqrtdenest.sqrt_biquadratic_denest",
        "integrals.rde.order_at",
        "integrals.rde.order_at_oo",
    ],
)
def test_signature(path):
    def shape(package):
        parts = path.split(".")
        obj = importlib.import_module(package + "." + ".".join(parts[:2]))
        for part in parts[2:]:
            obj = getattr(obj, part)
        return [
            (p.name, p.kind, str(p.default))
            for p in inspect.signature(obj).parameters.values()
        ]

    assert shape("sympy_bela") == shape("sympy")
