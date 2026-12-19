"""Tuple-compatible loads retain actual PH4 graph objects and copy aliases."""

import copy
import importlib
import pickle

import pytest


@pytest.fixture(params=["sympy", "sympy_bela"])
def m(request):
    return importlib.import_module(f"{request.param}.physics.mechanics")


@pytest.mark.parametrize("torque", [False, True])
def test_load_tuple_graph(m, torque):
    frame, point = m.ReferenceFrame("N"), m.Point("P")
    body = m.RigidBody("B", point, frame)
    cls = m.Torque if torque else m.Force
    load = cls(body, frame.x)
    location = frame if torque else point
    assert load.location is load[0] is location
    assert load.vector is load[1]
    assert type(copy.copy(load)) is type(load)
    with pytest.raises(AttributeError):
        load.location = location
    for protocol in range(6):
        if protocol < 2:
            with pytest.raises(NotImplementedError) as error:
                pickle.dumps(load, protocol)
            assert (
                str(error.value)
                == "Only pickle protocol 2 or higher is supported by SymPy"
            )
            continue
        restored = pickle.loads(pickle.dumps(load, protocol))
        assert type(restored) is type(load)
