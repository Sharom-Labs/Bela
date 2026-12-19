"""Custom-measure caches are scoped to a callable and a simplify call."""

import pytest
import sympy_bela.sympy as s
from sympy_bela._engine_tools import pure
from sympy_bela.sympy.core.cache import clear_cache


def expression():
    x, y = s.symbols("pure_measure_x pure_measure_y")
    return (x**2 + 2 * x + 1) / (x + 1) + s.sin(y) ** 2 + s.cos(y) ** 2


def run(marked):
    def measure(expr):
        return s.count_ops(expr)

    clear_cache()
    result = s.simplify(expression(), measure=pure(measure) if marked else measure)
    return s.srepr(result)


def test_pure_measure_gives_same_result():
    assert run(True).encode() == run(False).encode()


def test_bound_measure_is_wrapped():
    class Measure:
        def measure(self, expr):
            return s.count_ops(expr)

    plain, cached = Measure(), Measure()
    expr = expression()
    clear_cache()
    expected = s.srepr(s.simplify(expr, measure=plain.measure))
    clear_cache()
    actual = s.srepr(s.simplify(expr, measure=pure(cached.measure)))
    assert actual == expected


def test_measure_scopes_do_not_mix():
    @pure
    def ordinary(expr):
        return s.count_ops(expr)

    @pure
    def reverse(expr):
        return -s.count_ops(expr)

    expr = expression()
    expected = s.simplify(expr, measure=lambda e: -s.count_ops(e))
    s.simplify(expr, measure=ordinary)
    assert s.simplify(expr, measure=reverse) == expected
    assert s.simplify(expr, measure=ordinary) == s.simplify(expr)


def test_debug_detects_false_measure_promise(monkeypatch):
    count = 0

    @pure
    def stateful(expr):
        nonlocal count
        count += 1
        return count

    monkeypatch.setenv("BELA_PURE_DEBUG", "1")
    with pytest.raises(ValueError, match="declared pure.*different results"):
        s.simplify(expression(), measure=stateful)
    assert s.simplify(s.Symbol("pure_measure_after_error")) == s.Symbol(
        "pure_measure_after_error"
    )
