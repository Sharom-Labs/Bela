"""Optical media formulas and genuine property overrides match SymPy."""

import importlib

import pytest
import sympy
import sympy_bela.sympy as sympy_bela


@pytest.mark.parametrize("property_name", ["refractive_index", "speed", "n"])
@pytest.mark.parametrize("pp", [False, True])
def test_genuine_medium_property_overrides(property_name, pp):
    def run(lib):
        m = importlib.import_module(lib.__name__ + ".physics.optics.medium")
        u = importlib.import_module(lib.__name__ + ".physics.optics.utils")
        base = m.MediumPP if pp else m.MediumN
        value = 2 * m.c if property_name == "speed" else lib.Integer(3)
        cls = type("UserMedium", (base,), {property_name: property(lambda self: value)})
        label = lib.Symbol("material")
        medium = (
            cls(label, lib.Integer(2), lib.Integer(3))
            if pp
            else cls(label, lib.Integer(2))
        )
        return str(u.brewster_angle(1, medium))

    assert run(sympy_bela) == run(sympy)


def test_default_medium_formulas():
    m = importlib.import_module("sympy_bela.physics.optics.medium")
    u = importlib.import_module("sympy_bela.physics.optics.utils")
    medium = m.Medium("glass", n=sympy_bela.Rational(3, 2))
    material = m.Medium(
        "material", permittivity=sympy_bela.Rational(1, 299792458**2), permeability=4
    )
    assert u.brewster_angle(1, medium) == sympy_bela.atan(sympy_bela.Rational(3, 2))
    assert str(u.brewster_angle(1, material)) == "atan(2*meter/second)"
    assert u.critical_angle(medium, 1) == sympy_bela.asin(sympy_bela.Rational(2, 3))
    assert len(u.fresnel_coefficients(0, 1, medium)) == 4
    assert u.lens_makers_formula(medium, 1, 10, -10) == sympy_bela.Float(10)


@pytest.mark.parametrize("radius", [0, 0.0])
def test_primitive_radius_zero_keeps_python_exception(radius):
    def run(lib):
        u = importlib.import_module(lib.__name__ + ".physics.optics.utils")
        with pytest.raises(ZeroDivisionError) as exc:
            u.lens_makers_formula(lib.Rational(3, 2), 1, radius, 10)
        return str(exc.value)

    assert run(sympy_bela) == run(sympy)
