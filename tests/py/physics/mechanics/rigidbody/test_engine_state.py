"""Rigid body references, graph copying and dictionary write precedence."""

import copy
import importlib
import pickle

import pytest


@pytest.fixture(params=["sympy", "sympy_bela"])
def m(request):
    return importlib.import_module(f"{request.param}.physics.mechanics")


def test_body_reference_topology(m):
    frame, point = m.ReferenceFrame("N"), m.Point("C")
    inertia = m.Inertia(m.inertia(frame, 1, 2, 3), point)
    body = m.RigidBody("B", point, frame, 4, inertia)
    assert body.frame is frame and body.masscenter is point
    assert body.inertia.point is point
    deep = copy.deepcopy(body)
    assert deep.inertia.point is deep.masscenter
    assert deep.inertia.dyadic == deep.central_inertia
    for protocol in range(6):
        if protocol < 2:
            with pytest.raises(NotImplementedError) as error:
                pickle.dumps(body, protocol)
            assert (
                str(error.value)
                == "Only pickle protocol 2 or higher is supported by SymPy"
            )
            continue
        restored = pickle.loads(pickle.dumps(body, protocol))
        assert restored.inertia.point is restored.masscenter


def test_inertia_setter_failure_frontier(m):
    body = m.RigidBody("B")
    before = body.inertia
    with pytest.raises(TypeError, match="RigidBody inertia must be a tuple"):
        body.inertia = (body.frame.x, body.masscenter)
    assert body.inertia is before
