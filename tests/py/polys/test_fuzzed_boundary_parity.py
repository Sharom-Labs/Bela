"""Pinned regressions for polynomial boundary calls from the differential hunt."""

from importlib import import_module

import pytest
import sympy as sp
import sympy_bela.sympy as sr


def operation(lib, module, name):
    return getattr(import_module(f"{lib.__name__}.polys.{module}"), name)


def outcome(fn, *args):
    try:
        return "ok", str(fn(*args))
    except Exception as error:  # noqa: BLE001 - record public exception class
        return type(error).__name__, str(error)


@pytest.mark.parametrize("expr", ["x**2 + 2*x + 3", "x**2 + 2*x + 4"])
def test_negative_poly_coefficient_index(expr):
    expected = ("IndexError", "`n` must be non-negative, got -2")
    for lib in (sp, sr):
        poly = lib.Poly(lib.sympify(expr))
        assert outcome(poly.nth, -2) == expected
        assert poly.nth(0) != 0
        xy = lib.Poly(lib.sympify("x*y+x+1"))
        assert xy.nth(2, -2) == 0
        assert outcome(xy.nth, 1, -2) == expected


@pytest.mark.parametrize("name", ["dup_root_upper_bound", "dup_root_lower_bound"])
def test_empty_rational_root_bound(name):
    for lib in (sp, sr):
        fn = operation(lib, "rootisolation", name)
        assert fn([], lib.QQ) is None
        assert fn([], lib.ZZ) is None
        assert fn([1, -1], lib.ZZ) is not None


def test_field_lcm_with_zero_is_zero():
    fn = operation(sr, "euclidtools", "dup_ff_lcm")
    for product in ((), (1, 2)):
        assert fn((), product, sr.QQ) == fn(product, (), sr.QQ) == []


def test_negative_dense_euler_degree_is_undefined():
    fn = operation(sr, "appellseqs", "dup_euler")
    for n in (-2, -1):
        with pytest.raises(ValueError, match="nonnegative"):
            fn(n, sr.QQ)
    assert fn(0, sr.QQ) == [sr.QQ.one]


def test_negative_interpolation_point_count():
    for lib in (sp, sr):
        fn = operation(lib, "specialpolys", "interpolating_poly")
        x = lib.Symbol("x")
        assert outcome(fn, -1, x) == (
            "ValueError",
            "invalid literal for int() with base 10: 'x'",
        )
        assert fn(-1, x, [1], [2]) == 0
        assert fn(0, x) == 0
        assert fn(1, x, [0], [2]) == 2
