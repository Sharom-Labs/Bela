"""Wrapping geometry owns references, not snapshots of PH4 graph objects."""

import copy
import importlib
import pickle

import pytest


@pytest.fixture(params=["sympy", "sympy_bela"])
def m(request):
    return importlib.import_module(f"{request.param}.physics.mechanics")


def test_sphere_graph_and_pickle(m):
    p = m.Point("P")
    sphere = m.WrappingSphere(2, p)
    assert sphere.point is p
    assert copy.copy(sphere).point is p
    assert copy.deepcopy(sphere).point is not p
    sphere.radius = 3
    assert sphere.radius == 3
    for protocol in range(6):
        restored = pickle.loads(pickle.dumps(sphere, protocol))
        assert type(restored) is type(sphere) and str(restored.point) == "P"


def test_cylinder_normalization_and_live_center(m):
    frame, p = m.ReferenceFrame("N"), m.Point("P")
    cylinder = m.WrappingCylinder(2, p, 3 * frame.x)
    assert cylinder.axis == frame.x and cylinder.point is p
    assert copy.copy(cylinder).point is p
    cylinder.axis = 2 * frame.y
    assert cylinder.axis == frame.y
