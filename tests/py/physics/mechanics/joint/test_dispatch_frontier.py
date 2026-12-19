"""Joint signatures, ABCs and virtual constructor dispatch survive adoption."""

import importlib
import inspect

import pytest

KINDS = [
    "Joint",
    "PinJoint",
    "PrismaticJoint",
    "CylindricalJoint",
    "PlanarJoint",
    "SphericalJoint",
    "WeldJoint",
]


@pytest.mark.parametrize("kind", KINDS)
def test_constructor_signature(kind):
    reference = importlib.import_module("sympy.physics.mechanics.joint")
    candidate = importlib.import_module("sympy_bela.sympy.physics.mechanics.joint")
    assert str(inspect.signature(getattr(candidate, kind))) == str(
        inspect.signature(getattr(reference, kind))
    )
    assert str(inspect.signature(getattr(candidate, kind).__init__)) == str(
        inspect.signature(getattr(reference, kind).__init__)
    )


@pytest.mark.parametrize("backend", ["sympy", "sympy_bela"])
def test_abstract_joint_cannot_be_instantiated(backend):
    m = importlib.import_module(f"{backend}.physics.mechanics")
    joint_base = importlib.import_module(f"{backend}.physics.mechanics.joint").Joint
    parent, child = m.RigidBody("parent"), m.RigidBody("child")
    with pytest.raises(TypeError, match="abstract class Joint"):
        joint_base("J", parent, child)


@pytest.mark.parametrize("backend", ["sympy", "sympy_bela"])
def test_antiparallel_rotation_axis_uses_inequality(backend):
    m = importlib.import_module(f"{backend}.physics.mechanics")
    joint = importlib.import_module(f"{backend}.physics.mechanics.joint").Joint
    frame = m.ReferenceFrame("N")
    for axis, expected in [
        (-frame.x, frame.z),
        (-frame.y, frame.x),
        (-frame.z, frame.y),
    ]:
        assert joint._choose_rotation_axis(frame, axis) == expected
