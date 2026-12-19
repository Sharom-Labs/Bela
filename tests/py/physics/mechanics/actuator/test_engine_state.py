"""Actuator source state contracts, shared pathways and literal dictionary writes."""

import importlib
import pickle

import pytest


@pytest.fixture(params=["sympy", "sympy_bela"])
def m(request):
    return importlib.import_module(f"{request.param}.physics.mechanics")


@pytest.mark.parametrize(
    "kind",
    [
        "ForceActuator",
        "LinearSpring",
        "LinearDamper",
        "DuffingSpring",
        "CoulombKineticFriction",
    ],
)
def test_pathway_owner_and_parameter_authority(m, kind):
    p, q = m.Point("P"), m.Point("Q")
    path = m.LinearPathway(p, q)
    args = (
        (2, 3, path)
        if kind in ("DuffingSpring", "CoulombKineticFriction")
        else (2, path)
    )
    obj = getattr(m, kind)(*args)
    assert obj.pathway is path
    with pytest.raises(AttributeError, match="immutable"):
        obj.pathway = path
    for protocol in range(6):
        if protocol < 2:
            with pytest.raises(NotImplementedError) as error:
                pickle.dumps(obj, protocol)
            assert (
                str(error.value)
                == "Only pickle protocol 2 or higher is supported by SymPy"
            )
            continue
        restored = pickle.loads(pickle.dumps(obj, protocol))
        assert type(restored) is type(obj)
        assert str(restored.pathway.attachments[0]) == "P"


def test_torque_frame_alias_and_raw_write(m):
    frame = m.ReferenceFrame("N")
    obj = m.TorqueActuator(2, frame.x, frame, frame)
    assert obj.target_frame is obj.reaction_frame is frame
    with pytest.raises(AttributeError, match="immutable"):
        obj.torque = 3
