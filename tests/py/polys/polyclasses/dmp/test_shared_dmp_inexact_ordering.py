"""Inexact scalar runtime protocols compose shared DMP sequence ordering."""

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
    "mode", ["canonical", "raw_left", "raw_right", "infinite", "nan"]
)
def test_real_ordering_retains_runtime_numeric_semantics(library, name, op, mode):
    s = import_compat(library)
    cls = importlib.import_module(library + ".polys.polyclasses").DMP
    k = s.RR
    left, right = [k(1), k(0.5)], [k(1), k(0.75)]
    if mode == "raw_left":
        left = [1, 0.5]
    if mode == "raw_right":
        right = [1, 0.75]
    if mode == "infinite":
        left = [k(1), k(float("inf"))]
    if mode == "nan":
        left = [k(1), k(float("nan"))]
    f, g = cls.new(left, k, 0), cls.new(right, k, 0)
    expected = op(f.to_list(), g.to_list())
    assert op(f, g) == expected


@pytest.mark.parametrize("library", ["sympy", "sympy_bela"])
@pytest.mark.parametrize("name,op", OPS)
@pytest.mark.parametrize("equal", [False, True])
def test_complex_ordering_retains_equal_prefixes_and_source_errors(
    library, name, op, equal
):
    s = import_compat(library)
    cls = importlib.import_module(library + ".polys.polyclasses").DMP
    f = cls.new([s.CC(1), s.CC(2)], s.CC, 0)
    g = cls.new([s.CC(1), s.CC(2 if equal else 3)], s.CC, 0)
    if equal:
        expected = op(f.to_list(), g.to_list())
        assert op(f, g) == expected
    else:
        with pytest.raises(TypeError) as expected:
            op(f.to_list(), g.to_list())
        with pytest.raises(TypeError) as actual:
            op(f, g)
        assert str(actual.value) == str(expected.value)


@pytest.mark.parametrize("library", ["sympy", "sympy_bela"])
@pytest.mark.parametrize("name,op", OPS)
@pytest.mark.parametrize("mode", ["same_dmp", "shared_scalar", "distinct_scalar"])
def test_real_nan_sequence_identity_survives_snapshot_call(library, name, op, mode):
    s = import_compat(library)
    cls = importlib.import_module(library + ".polys.polyclasses").DMP
    nan = s.RR(float("nan"))
    other = nan if mode != "distinct_scalar" else s.RR(float("nan"))
    if mode == "distinct_scalar":
        assert nan is not other
    f = cls.new([s.RR(1), nan], s.RR, 0)
    g = f if mode == "same_dmp" else cls.new([s.RR(1), other], s.RR, 0)
    expected = op(f.to_list(), g.to_list())
    assert op(f, g) == expected
    if mode == "distinct_scalar":
        assert expected is False
    else:
        assert expected == op(2, 2)


@pytest.mark.parametrize("library", ["sympy", "sympy_bela"])
@pytest.mark.parametrize("name,op", OPS)
@pytest.mark.parametrize("same_dmp", [False, True])
def test_complex_nan_shared_identity_survives_snapshot_call(
    library, name, op, same_dmp
):
    s = import_compat(library)
    cls = importlib.import_module(library + ".polys.polyclasses").DMP
    nan = s.CC(float("nan"))
    f = cls.new([s.CC(1), nan], s.CC, 0)
    g = f if same_dmp else cls.new([s.CC(1), nan], s.CC, 0)
    expected = op(2, 2)
    assert op(f, g) == expected


@pytest.mark.parametrize("library", ["sympy", "sympy_bela"])
def test_nan_alias_across_positional_and_keyword_operands(library):
    s = import_compat(library)
    cls = importlib.import_module(library + ".polys.polyclasses").DMP
    nan = s.RR(float("nan"))
    f, g = cls.new([nan], s.RR, 0), cls.new([nan], s.RR, 0)
    assert f.__le__(g=g) is True
