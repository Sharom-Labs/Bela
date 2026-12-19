"""Boolean pattern selection honors the active simplify measure."""

import pytest
import sympy
import sympy_bela.sympy as sympy_bela


@pytest.mark.parametrize("kind", ["and", "or"])
@pytest.mark.parametrize("cost", [None, 1, 3.5])
def test_pattern_simplify_measure(kind, cost):
    def outcome(module):
        x = module.Symbol("x")
        expr = (
            module.And(module.Ne(x, 0), module.Le(x, 0))
            if kind == "and"
            else module.Or(module.Eq(x, 0), module.Lt(x, 0))
        )
        kwargs = {} if cost is None else {"measure": lambda _: cost}
        return module.srepr(module.simplify(expr, **kwargs))

    assert outcome(sympy_bela) == outcome(sympy)


def test_custom_measure_does_not_poison_default_measure():
    def outcomes(module):
        x = module.Symbol("x")
        expr = module.And(module.Ne(x, 0), module.Le(x, 0))
        return [
            module.srepr(module.simplify(expr, **kw))
            for kw in [{}, {"measure": lambda _: 1}, {}, {"measure": lambda _: 1}]
        ]

    assert outcomes(sympy_bela) == outcomes(sympy)


def test_pattern_negative_operation_measure():
    def outcome(module):
        x = module.Symbol("x")
        expr = module.And(module.Ne(x, 0), module.Le(x, 0))
        return module.srepr(
            module.simplify(expr, measure=lambda e: -module.count_ops(e))
        )

    assert outcome(sympy_bela) == outcome(sympy)
