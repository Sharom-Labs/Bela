"""Shared operand dispatch, unsupported singleton and actual user overrides."""

import importlib

import pytest
from compat_imports import import_compat


def objects(library):
    s = import_compat(library)
    cls = importlib.import_module(library + ".polys.polyclasses").DMP
    return s, cls.new([2, 4], s.ZZ, 0), cls.new([1], s.ZZ, 0)


@pytest.mark.parametrize("library", ["sympy", "sympy_bela"])
def test_scalar_and_polynomial_dispatch(library):
    _, f, g = objects(library)
    assert (f + 2).to_list() == (2 + f).to_list() == [2, 6]
    assert (f - 2).to_list() == [2, 2]
    assert (2 - f).to_list() == [-2, -2]
    assert (f * 2).to_list() == (2 * f).to_list() == [4, 8]
    # Deliberately surprising pinned DMP scalar true-division behavior.
    assert (f / 2).to_list() == [4, 8]
    assert (f // 2).to_list() == [1, 2]
    assert (f + g).to_list() == [2, 5]
    assert (f / g).to_list() == (f // g).to_list() == [2, 4]


@pytest.mark.parametrize("library", ["sympy", "sympy_bela"])
@pytest.mark.parametrize(
    "method", ["__add__", "__sub__", "__mul__", "__truediv__", "__radd__", "__rmul__"]
)
def test_unsupported_operand_is_the_singleton(library, method):
    _, f, _ = objects(library)
    assert getattr(f, method)(object()) is NotImplemented


@pytest.mark.parametrize("library", ["sympy", "sympy_bela"])
def test_unsupported_allows_actual_reflected_override(library):
    _, f, _ = objects(library)
    result = object()

    class Right:
        def __radd__(self, other):
            assert other is f
            return result

    assert f + Right() is result


@pytest.mark.parametrize("library", ["sympy", "sympy_bela"])
def test_rational_neg_add_mul_pow(library):
    s = import_compat(library)
    cls = importlib.import_module(library + ".polys.polyclasses").DMP
    p, q = cls([1, 1], s.QQ), cls([1, -1], s.QQ)
    assert (-p).to_list() == [-s.QQ.one, -s.QQ.one]
    assert (p + q).to_list() == [s.QQ(2), s.QQ.zero]
    assert (p * q).to_list() == [s.QQ.one, s.QQ.zero, -s.QQ.one]
    assert (q**2).to_list() == [s.QQ.one, -s.QQ(2), s.QQ.one]
