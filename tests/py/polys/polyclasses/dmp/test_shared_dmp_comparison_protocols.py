"""DMP equality: strict domain comparison and reflected results."""

import importlib

import pytest
from compat_imports import import_compat


def values(library):
    s = import_compat(library)
    cls = importlib.import_module(library + ".polys.polyclasses").DMP
    return s, cls.new([1, 2], s.ZZ, 0), cls.new([1, 2], s.QQ, 0)


@pytest.mark.parametrize("library", ["sympy", "sympy_bela"])
def test_comparison_and_strict_domain_protocol(library):
    _, f, g = values(library)
    assert f == g
    assert (f != g) is False
    assert f.eq(g) and not f.ne(g)
    assert not f.eq(g, strict=True) and f.ne(g, strict=True)
    other = object()
    assert f.__eq__(other) is f.__ne__(other) is NotImplemented
    assert not f.eq(other) and f.ne(other)


@pytest.mark.parametrize("library", ["sympy", "sympy_bela"])
def test_reflected_equality_keeps_raw_result(library):
    _, f, _ = values(library)
    marker = object()

    class Other:
        def __eq__(self, other):
            assert other is f
            return marker

    other = Other()
    assert f.eq(other) is marker
    assert not f.ne(other)
