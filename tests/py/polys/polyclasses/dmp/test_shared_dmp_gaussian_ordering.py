"""Gaussian ordering is imaginary-first and intentionally only defines <."""

import importlib
import operator

import pytest
from compat_imports import import_compat


@pytest.mark.parametrize("library", ["sympy", "sympy_bela"])
@pytest.mark.parametrize("domain", ["ZZ_I", "QQ_I"])
@pytest.mark.parametrize(
    "name,op",
    [
        ("__lt__", operator.lt),
        ("__gt__", operator.gt),
        ("__le__", operator.le),
        ("__ge__", operator.ge),
    ],
)
@pytest.mark.parametrize("equal", [False, True])
def test_gaussian_sequence_ordering_matches_reference(library, domain, name, op, equal):
    s = import_compat(library)
    cls = importlib.import_module(library + ".polys.polyclasses").DMP
    k = getattr(s, domain)
    left, right = k(100, 1), k(-100, 2)
    if equal:
        right = k(100, 1)
    f = cls.new([k(1), left], k, 0)
    g = cls.new([k(1), right], k, 0)
    if not equal and name in ("__le__", "__ge__"):
        with pytest.raises(TypeError) as expected:
            op(f.to_list(), g.to_list())
        with pytest.raises(TypeError) as actual:
            op(f, g)
        assert str(actual.value) == str(expected.value)
    else:
        expected = op(f.to_list(), g.to_list())
        assert op(f, g) == expected
        if not equal:
            assert expected is (name == "__lt__")


@pytest.mark.parametrize("library", ["sympy", "sympy_bela"])
@pytest.mark.parametrize("domain", ["ZZ_I", "QQ_I"])
def test_gaussian_scalar_inherited_ordering_is_not_implemented(library, domain):
    s = import_compat(library)
    value = getattr(s, domain)(1, 2)
    assert value.__le__(value) is NotImplemented
    assert value.__ge__(value) is NotImplemented
    for op in (operator.le, operator.ge):
        with pytest.raises(TypeError):
            op(value, value)


@pytest.mark.parametrize("library", ["sympy", "sympy_bela"])
def test_gaussian_rational_fractional_imaginary_parts(library):
    s = import_compat(library)
    cls = importlib.import_module(library + ".polys.polyclasses").DMP
    f = cls.new([s.QQ_I(100, s.QQ(1, 2))], s.QQ_I, 0)
    g = cls.new([s.QQ_I(-100, s.QQ(3, 4))], s.QQ_I, 0)
    assert (f < g) is True
