"""Scalar beam fields are shared; live history containers retain their identity."""

import copy
import gc
import weakref

import pytest
import sympy_bela.sympy as sympy_bela
from sympy_bela.sympy.physics.continuum_mechanics.beam import Beam


def beam():
    b = Beam(5, 2, 3, area=4)
    b.apply_load(3, 1, -1)
    return b


def test_independent_deepcopy_and_weak_wrapper_lifetime():
    enabled = gc.isenabled()
    gc.disable()
    try:
        b = beam()
        copied = copy.deepcopy(b)
        b.apply_load(7, 3, -1)
        assert len(copied.applied_loads) == 1 and copied.load != b.load
        weak = weakref.ref(b)
        del b
        # Only the freshly allocated wrapper needs to be collected.
        gc.collect(0)
        assert weak() is None
    finally:
        if enabled:
            gc.enable()


def test_symbol_identity_is_preserved():
    x = sympy_bela.Symbol("beam_x")
    b = Beam(5, 2, 3, variable=x)
    assert b.variable is x


def test_user_override_is_called_only_as_an_override():
    class UserBeam(Beam):
        def shear_force(self):
            return self.variable**2

    b = UserBeam(5, 2, 3, area=4)
    assert b.bending_moment() == b.variable**3 / 3
    assert b.shear_stress() == b.variable**2 / 4


@pytest.mark.parametrize("method", ["shear_force", "bending_moment", "shear_stress"])
def test_loaded_beam_matches_live_sympy(method):
    from sympy.physics.continuum_mechanics.beam import Beam as Reference

    expected = Reference(5, 2, 3, area=4)
    expected.apply_load(3, 1, -1)
    b = beam()
    assert str(getattr(b, method)()) == str(getattr(expected, method)())


def test_contraflexure_query_and_user_moment_override():
    b = Beam(5, 2, 3)
    b.apply_load(3, 0, -1)
    b.apply_load(-6, 2, -1)
    assert b.point_cflexure() == [sympy_bela.Integer(4)]

    class UserBeam(Beam):
        def bending_moment(self):
            x = self.variable
            return -3 * sympy_bela.SingularityFunction(
                x, 0, 1
            ) + 6 * sympy_bela.SingularityFunction(x, 2, 1)

    assert UserBeam(5, 2, 3).point_cflexure() == [sympy_bela.Integer(4)]
