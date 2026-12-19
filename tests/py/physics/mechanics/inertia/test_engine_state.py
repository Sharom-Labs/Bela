"""Inertia's tuple payload, empty slots, and child graph are real layouts."""

import copy
import importlib

import pytest


@pytest.fixture(params=["sympy", "sympy_bela"])
def mechanics(request):
    return importlib.import_module(f"{request.param}.physics.mechanics")


def test_inertia_tuple_without_dictionary(mechanics):
    m = mechanics
    n, p = m.ReferenceFrame("N"), m.Point("P")
    d = m.inertia(n, 1, 2, 3)
    record = m.Inertia(d, p)
    assert tuple(record) == (d, p)
    assert record.dyadic is d and record.point is p
    with pytest.raises(AttributeError):
        record.point = m.Point("Q")
    assert type(copy.deepcopy(record)) is type(record)
