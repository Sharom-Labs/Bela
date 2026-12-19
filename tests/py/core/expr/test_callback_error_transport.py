"""Callback errors must travel with Rust trials, never leak into later calls."""

import builtins

import pytest
import sympy
import sympy_bela.sympy as sympy_bela


@pytest.mark.parametrize("error_name", ["ValueError", "TypeError", "ZeroDivisionError"])
@pytest.mark.parametrize("symbolic", [False, True])
def test_random_initial_probe_error_scope(error_name, symbolic):
    def outcome(module):
        error_type = getattr(builtins, error_name)

        class AlwaysFail(module.Function):
            nargs = 1

            def _eval_evalf(self, prec):
                raise error_type("bad initial probe")

        expr = AlwaysFail(module.Symbol("x") if symbolic else module.Integer(1))
        outcomes = []
        for _ in range(2):
            try:
                outcomes.append(("ok", module.srepr(expr._random())))
            except Exception as error:  # noqa: BLE001 - compare the error
                outcomes.append(("err", type(error).__name__, str(error)))
            outcomes.append(module.srepr(module.Integer(7)))
        return outcomes

    assert outcome(sympy_bela) == outcome(sympy)


@pytest.mark.parametrize("symbolic", [False, True])
def test_foreign_error_preserves_identity_args_and_lazy_str(symbolic):
    def outcome(module):
        events = []

        class ProbeError(ValueError):
            def __str__(self):
                events.append("str")
                return "rendered error"

        original = ProbeError("payload", 17)

        class AlwaysFail(module.Function):
            nargs = 1

            def _eval_evalf(self, prec):
                raise original

        expr = AlwaysFail(module.Symbol("x") if symbolic else module.Integer(1))
        outcomes = []
        for _ in range(2):
            try:
                outcomes.append(("ok", module.srepr(expr._random())))
            except ProbeError as error:
                outcomes.append(("err", error is original, error.args))
            outcomes.append(module.srepr(module.Integer(7)))
        return outcomes, events

    assert outcome(sympy_bela) == outcome(sympy)
