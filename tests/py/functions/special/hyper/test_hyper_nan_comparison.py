"""Hyper's radius check is a relational construction, not a sign query."""

import pytest
import sympy
import sympy_bela.sympy as sympy_bela


@pytest.mark.parametrize("p,q", [(0, 1), (1, 1), (2, 1), (3, 1)])
@pytest.mark.parametrize("argument", ["nan", "lifted_nan", "symbol", "zero"])
@pytest.mark.parametrize("evaluate", [True, False])
@pytest.mark.parametrize("global_evaluate", [True, False])
def test_hyper_radius_comparison(p, q, argument, evaluate, global_evaluate):
    def outcome(module):
        z = {
            "nan": module.nan,
            "lifted_nan": module.polar_lift(module.nan),
            "symbol": module.Symbol("x"),
            "zero": module.Integer(0),
        }[argument]
        try:
            with module.evaluate(global_evaluate):
                value = module.hyper(
                    [module.Rational(1, 2)] * p, [1] * q, z, evaluate=evaluate
                )
            return "ok", module.srepr(value)
        except Exception as error:  # noqa: BLE001 - compare the error
            return "err", type(error).__name__, str(error), repr(error.args)

    assert outcome(sympy_bela) == outcome(sympy)


@pytest.mark.parametrize("name", ["elliptic_k", "elliptic_e"])
def test_elliptic_series_comparison_error(name):
    def outcome(module):
        x = module.Symbol("x")
        try:
            value = module.series(
                getattr(module, name)(module.sech(x)), x, module.oo, 3
            )
            return "ok", module.srepr(value)
        except Exception as error:  # noqa: BLE001 - compare the error
            return "err", type(error).__name__, str(error), repr(error.args)

    assert outcome(sympy_bela) == outcome(sympy)
