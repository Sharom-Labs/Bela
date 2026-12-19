"""Dyadic component ownership and constructor mutation, alongside SymPy."""

import copy
import importlib

import pytest


@pytest.mark.parametrize("engine", ["sympy", "sympy_bela"])
def test_deepcopy_reconnects_basis_frame(engine):
    vector = importlib.import_module(f"{engine}.physics.vector")
    frame = vector.ReferenceFrame("A")
    value = frame.x.outer(frame.y)
    deep = copy.deepcopy(value)
    assert deep.args is not value.args
    left, right = deep.args[0][1:]
    left_frame = left.args[0][1]
    right_frame = right.args[0][1]
    assert left_frame is right_frame
    assert left_frame is not frame
    assert left_frame.x is left
    assert left_frame.y is right
