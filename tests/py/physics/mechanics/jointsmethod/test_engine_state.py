"""Deprecated JointsMethod retains actual joint/body graphs and live fields."""

import copy
import importlib
import pickle
import warnings

import pytest


@pytest.mark.parametrize("backend", ["sympy", "sympy_bela"])
@pytest.mark.parametrize("body_newtonion", [False, True])
def test_jointsmethod_owner_graph(backend, body_newtonion):
    m = importlib.import_module(f"{backend}.physics.mechanics")
    parent, child = m.RigidBody("parent"), m.RigidBody("child")
    joint = m.PinJoint("J", parent, child)
    with warnings.catch_warnings(record=True) as recorded:
        warnings.simplefilter("always")
        obj = m.JointsMethod(parent if body_newtonion else parent.frame, joint)
    assert any(
        "JointsMethod class is deprecated" in str(item.message) for item in recorded
    )
    assert obj.frame is parent.frame
    assert obj.bodies == [child, parent]
    assert obj.q == joint.coordinates and obj.u == joint.speeds
    assert obj.kdes == joint.kdes and obj.method is None
    deep = copy.deepcopy(obj)
    assert deep.frame is deep.bodies[1].frame
    for protocol in range(2, 6):
        restored = pickle.loads(pickle.dumps(obj, protocol))
        assert restored.frame is restored.bodies[1].frame
