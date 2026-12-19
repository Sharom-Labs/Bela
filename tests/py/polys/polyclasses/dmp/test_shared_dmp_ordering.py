"""Shared DMP ordering delegates actual rich results, not their truth."""

import importlib
import operator

import pytest
from compat_imports import import_compat

OPS = [
    ("__lt__", operator.lt),
    ("__le__", operator.le),
    ("__gt__", operator.gt),
    ("__ge__", operator.ge),
]


@pytest.mark.parametrize("library", ["sympy", "sympy_bela"])
@pytest.mark.parametrize("name,op", OPS)
@pytest.mark.parametrize(
    "level,left,right",
    [(0, [1, 2], [1, 3]), (0, [1], [1, 0]), (1, [[1], [2]], [[1], [3]]), (0, [], [])],
)
def test_ordering_is_reference_list_order(library, name, op, level, left, right):
    s = import_compat(library)
    cls = importlib.import_module(library + ".polys.polyclasses").DMP
    f, g = cls.new(left, s.ZZ, level), cls.new(right, s.QQ, level)
    a, b = f.unify_DMP(g)
    assert op(f, g) == op(a.to_list(), b.to_list())


@pytest.mark.parametrize("library", ["sympy", "sympy_bela"])
@pytest.mark.parametrize("name,op", OPS)
def test_ordering_preserves_reference_raw_float_rational_rejection(library, name, op):
    s = import_compat(library)
    cls = importlib.import_module(library + ".polys.polyclasses").DMP
    f = cls.new([1, 0.5], s.QQ, 0)
    g = cls.new([s.QQ(1), s.QQ(3, 4)], s.QQ, 0)
    with pytest.raises(TypeError) as expected:
        op(f.to_list(), g.to_list())
    with pytest.raises(TypeError) as actual:
        op(f, g)
    assert str(actual.value) == str(expected.value)


@pytest.mark.parametrize("library", ["sympy", "sympy_bela"])
@pytest.mark.parametrize("name,op", OPS)
def test_ordering_does_not_round_raw_integers_to_float(library, name, op):
    s = import_compat(library)
    cls = importlib.import_module(library + ".polys.polyclasses").DMP
    integer, floating = 2**53 + 1, float(2**53)
    f, g = cls.new([integer], s.QQ, 0), cls.new([floating], s.QQ, 0)
    assert op(f, g) == op(integer, floating)
