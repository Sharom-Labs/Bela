"""Snell geometry and number-conversion policies execute in common Rust."""

import importlib

import pytest
import sympy
import sympy_bela.sympy as sympy_bela


@pytest.mark.parametrize("kind", ["list", "tuple", "matrix", "immutable", "ray"])
def test_snell_result_and_geometry(kind):
    def run(lib):
        u = importlib.import_module(lib.__name__ + ".physics.optics.utils")
        incident = [1, 1, 0]
        normal = [0, 1, 0]
        if kind == "tuple":
            incident, normal = tuple(incident), tuple(normal)
        elif kind in ("matrix", "immutable"):
            cls = lib.Matrix if kind == "matrix" else lib.ImmutableMatrix
            incident, normal = cls(incident), cls(normal)
        elif kind == "ray":
            origin = lib.Point3D(0, 0, 0)
            incident = lib.Ray3D(origin, lib.Point3D(*incident))
            normal = lib.Ray3D(origin, lib.Point3D(*normal))
        value = u.refraction_angle(incident, 1, 2, normal=normal)
        return str(value), type(value).__name__

    assert run(sympy_bela) == run(sympy)


def test_angle_float_callback_and_binary_pi_endpoint():
    u = importlib.import_module("sympy_bela.physics.optics.utils")
    reference = importlib.import_module("sympy.physics.optics.utils")

    class Angle:
        def __float__(self):
            return 0.3

    assert str(u.refraction_angle(Angle(), 1, 2)) == str(
        reference.refraction_angle(Angle(), 1, 2)
    )
    assert str(u.refraction_angle(sympy_bela.pi / 2, 1, 2)) == str(
        reference.refraction_angle(sympy.pi / 2, 1, 2)
    )
