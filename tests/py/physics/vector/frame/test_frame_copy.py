"""ReferenceFrame deepcopy topology, alongside SymPy."""

import copy
import importlib

import pytest


@pytest.fixture(params=["sympy", "sympy_bela"])
def vector(request):
    return importlib.import_module(f"{request.param}.physics.vector")


def assert_basis_and_coordinates(frame):
    for index, basis in enumerate((frame.x, frame.y, frame.z)):
        assert basis.args[0][1] is frame
        assert frame[index].frame is frame
        assert frame[index] is frame.varlist[index]


def test_deepcopy_rebuilds_coordinate_identity_and_back_edges(vector):
    frame = vector.ReferenceFrame("A")
    deep = copy.deepcopy(frame)
    assert deep is not frame
    assert deep.index == frame.index
    assert_basis_and_coordinates(deep)
    for index in range(3):
        assert deep[index] is not frame[index]
        assert deep[index] != frame[index]
        assert deep[index].name == frame[index].name


def test_coordinate_deepcopy_copies_its_retained_frame(vector):
    frame = vector.ReferenceFrame("A")
    coordinate = copy.deepcopy(frame[0])
    assert coordinate is not frame[0]
    assert coordinate.frame is not frame
    assert coordinate != frame[0]
    assert coordinate.name == frame[0].name
