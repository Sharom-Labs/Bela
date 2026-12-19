"""The target algebraic domain supplies a standalone ANP's missing parent."""

import importlib

import pytest
from compat_imports import import_compat


@pytest.mark.parametrize("library", ["sympy_bela", "sympy"])
def test_standalone_anp_in_source_polynomial(library):
    s = import_compat(library)
    ANP = importlib.import_module(library + ".polys.polyclasses").ANP
    field = s.QQ.algebraic_field(s.sqrt(2))
    one = ANP([s.QQ(1)], [s.QQ(1), s.QQ(0), s.QQ(-2)], s.QQ)
    ring, x, _ = s.ring("x,y", field)
    value = one * x + one
    assert str(value) == f"x + {one}"
    assert field.to_sympy(one) == 1
    coefficient, factors = ring.dmp_ext_factor(value)
    assert coefficient == one
    assert factors == [(value, 1)]
