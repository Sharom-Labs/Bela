"""Slots use public common descriptors, retaining actual class overrides."""

import importlib
import operator

import pytest
from compat_imports import import_compat


@pytest.mark.parametrize("library", ["sympy", "sympy_bela"])
def test_slots_preserve_trusted_coefficients(library):
    s = import_compat(library)
    cls = importlib.import_module(library + ".polys.polyclasses").DMP
    f = cls.new([-2, 3], s.QQ, 0)
    # Unary + is an existing bela extension, not a pinned DMP protocol.
    if library == "sympy":
        with pytest.raises(TypeError):
            operator.pos(f)
    else:
        assert (+f).to_list() == f.to_list()
    for result, expected in [(-f, [2, -3]), (abs(f), [2, 3])]:
        assert result.to_list() == expected
        assert all(type(c) is int for c in result.to_list())
    assert (f**2).to_list() == [4, -12, 9]
    g = cls.new([1, 1], s.QQ, 0)
    quotient, remainder = divmod(f, g)
    assert quotient.to_list() == (f // g).to_list() == [-2]
    assert remainder.to_list() == (f % g).to_list() == [5]
