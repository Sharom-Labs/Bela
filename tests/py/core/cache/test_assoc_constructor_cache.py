"""AssocOp.__new__ caches by Python equality, with shared Add/Mul LRU."""

from importlib import import_module

import pytest
import sympy
import sympy_bela.sympy as sympy_bela


@pytest.mark.parametrize("constructor", ["Add", "Mul"])
@pytest.mark.parametrize("entries", [0, 998, 1001])
@pytest.mark.parametrize("touch", [False, True])
@pytest.mark.parametrize("filler", ["Add", "Mul"])
def test_constructor_representative_and_eviction(
    constructor, entries, touch, filler, sympy_reference
):
    def run(module):
        import_module(module.__name__ + ".core.cache").clear_cache()
        x, y, z = module.symbols("cache_x cache_y cache_z")
        f = module.Function("cache_f")
        a = module.Subs(f(x), x, 0)
        b = module.Subs(f(y), y, 0)
        ctor = getattr(module, constructor)
        first = ctor(a, 2)
        immediate = ctor(b, 2)
        for i in range(entries):
            getattr(module, filler)(z, module.Integer(i + 5))
            if touch and i == 500:
                ctor(a, 2)
        after = ctor(b, 2)
        return tuple(map(module.srepr, [first, immediate, after]))

    expected = sympy_reference.expected_value(
        (
            "test_constructor_representative_and_eviction",
            constructor,
            entries,
            touch,
            filler,
        ),
        lambda: run(sympy),
    )
    assert run(sympy_bela) == expected


@pytest.mark.parametrize("constructor", ["Add", "Mul"])
def test_constructor_clear_cache_restarts_representative(constructor, sympy_reference):
    def run(module):
        clear = import_module(module.__name__ + ".core.cache").clear_cache
        clear()
        x, y = module.symbols("clear_x clear_y")
        f = module.Function("clear_f")
        ctor = getattr(module, constructor)
        a = module.Subs(f(x), x, 0)
        b = module.Subs(f(y), y, 0)
        before = module.srepr(ctor(a, 2))
        clear()
        after = module.srepr(ctor(b, 2))
        return before, after

    expected = sympy_reference.expected_value(
        (
            "test_constructor_clear_cache_restarts_representative",
            constructor,
        ),
        lambda: run(sympy),
    )
    assert run(sympy_bela) == expected


@pytest.mark.parametrize("source", ["rf(x,x)", "ff(x,x)", "ff(x-1,acsc(1/x))"])
@pytest.mark.parametrize("order", [2, 3, 4])
def test_subs_order_in_mixed_partial_series(source, order, sympy_reference):
    def run(module):
        ns = vars(module).copy()
        ns["x"] = module.Symbol("x")
        e = eval(source, ns)
        return module.srepr(e.nseries(ns["x"], 0, order))

    expected = sympy_reference.expected_value(
        (
            "test_subs_order_in_mixed_partial_series",
            source,
            order,
        ),
        lambda: run(sympy),
    )
    if "Symbol('_xi - 1')" in expected:
        # SymPy takes the inner point for a variable that it then can't
        # replace, and loses the mixed derivative at the point.
        mixed = "x**2*Subs(Derivative(ff(_xi_1, _xi_2), _xi_1, _xi_2), (_xi_2, _xi_1), (0, -1))"
        x = sympy_bela.Symbol("x")
        series = sympy_bela.ff(x - 1, sympy_bela.acsc(1 / x)).nseries(x, 0, order)
        assert series.free_symbols == {x}
        assert mixed.replace("ff", "FallingFactorial") in str(series)
        return
    assert run(sympy_bela) == expected


@pytest.mark.parametrize("constructor", ["Add", "Mul"])
def test_failing_constructor_sort_is_not_cached(constructor):
    def run(module):
        x, z = module.symbols("failure_x failure_z")
        f = module.Function("failure_f")
        a = module.Subs(f(x), (x, z), (0, 1))
        b = module.Subs(f(x), (x, z), (0, 2))
        ctor = getattr(module, constructor)
        results = []
        for _ in range(3):
            try:
                ctor(a, b)
                results.append("made")
            except Exception as error:  # noqa: BLE001 - compare the error
                results.append(type(error).__name__)
        return results

    reference = run(sympy)
    assert reference == ["TypeError"] * 3
    assert run(sympy_bela) == reference
