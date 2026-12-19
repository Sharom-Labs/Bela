"""Legacy Body's C3 owner graph and writable load authority."""

import copy
import importlib
import warnings

import pytest


@pytest.fixture(params=["sympy", "sympy_bela"])
def mechanics(request):
    return importlib.import_module(f"{request.param}.physics.mechanics")


def body(m, name, **kwargs):
    with warnings.catch_warnings():
        warnings.simplefilter("ignore")
        return m.Body(name, **kwargs)


def test_legacy_body_graph_and_copy(mechanics):
    m = mechanics
    center = m.Point("C")
    frame = m.ReferenceFrame("N")
    b = body(m, "B", masscenter=center, frame=frame, mass=1)
    assert b.masscenter is center and b.point is center and b.frame is frame
    assert b.__class__.__mro__[1:3] == (m.RigidBody, m.Particle)
    b.apply_force(frame.x)
    assert b.loads == [(center, frame.x)]
    deep = copy.deepcopy(b)
    assert deep.loads[0][0] is deep.masscenter


def test_legacy_reaction_load_aliases(mechanics):
    m = mechanics
    n = m.ReferenceFrame("N")
    left, right = body(m, "left", mass=1, frame=n), body(m, "right", mass=2, frame=n)
    left.apply_force(n.x, reaction_body=right)
    assert left.loads == [(left.masscenter, n.x)]
    assert right.loads == [(right.masscenter, -n.x)]
