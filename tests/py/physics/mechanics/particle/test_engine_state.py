"""PH5 Particle spike: actual graph aliases and runtime instance authority."""

import importlib
import inspect
import pickle

import pytest
from compat_imports import import_compat


@pytest.fixture(params=["sympy", "sympy_bela"])
def mechanics(request):
    return importlib.import_module(f"{request.param}.physics.mechanics")


def test_public_signatures():
    reference = importlib.import_module("sympy.physics.mechanics")
    actual = importlib.import_module("sympy_bela.sympy.physics.mechanics")
    reference_base = importlib.import_module(
        "sympy.physics.mechanics.body_base"
    ).BodyBase
    actual_base = importlib.import_module(
        "sympy_bela.sympy.physics.mechanics.body_base"
    ).BodyBase
    assert str(inspect.signature(actual_base)) == str(inspect.signature(reference_base))
    assert str(inspect.signature(actual.Particle)) == str(
        inspect.signature(reference.Particle)
    )
    for name in (
        "__init__",
        "angular_momentum",
        "linear_momentum",
        "kinetic_energy",
        "parallel_axis",
    ):
        assert str(inspect.signature(getattr(actual.Particle, name))) == str(
            inspect.signature(getattr(reference.Particle, name))
        )


def test_shared_center_and_raw_dictionary(mechanics):
    m = mechanics
    center = m.Point("C")
    p = m.Particle("P", center, 3)
    q = m.Particle("Q", center, 4)
    assert p.point is p.masscenter is q.masscenter is center
    p.mass = 5
    assert str(p.mass) == "5"


def test_mass_sympification_protocol(mechanics):
    root = import_compat(mechanics.__name__.split(".")[0])
    p = mechanics.Particle("P")
    p.mass = None
    assert p.mass is None
    p.mass = "1/2"
    assert p.mass == root.Rational(1, 2)
    calls = []
    converted = root.Symbol("converted")

    class Scalar:
        def _sympy_(self):
            calls.append("convert")
            return converted

    p.mass = Scalar()
    assert p.mass is converted and calls == ["convert"]


@pytest.mark.parametrize("protocol", range(6))
def test_pickle_graph(mechanics, protocol):
    p = mechanics.Particle("P")
    if protocol < 2:
        with pytest.raises(NotImplementedError) as error:
            pickle.dumps(p, protocol)
        assert (
            str(error.value) == "Only pickle protocol 2 or higher is supported by SymPy"
        )
        return
    rebuilt = pickle.loads(pickle.dumps(p, protocol))
    assert type(rebuilt) is type(p)


def test_setter_order_and_failed_initialization(mechanics):
    p = mechanics.Particle("P", mass=2)
    assert str(p.mass) == "2"
    with pytest.raises(
        TypeError, match="The body's center of mass must be a Point object"
    ):
        mechanics.Particle("bad", "not a point", 7)


def test_particle_math_uses_live_ph4_graph(mechanics):
    m = mechanics
    frame = m.ReferenceFrame("N")
    origin = m.Point("O")
    center = origin.locatenew("C", 2 * frame.x)
    center.set_vel(frame, 3 * frame.y)
    p = m.Particle("P", center, 2)
    assert p.linear_momentum(frame) == 6 * frame.y
    assert p.angular_momentum(origin, frame) == 12 * frame.z
    assert p.kinetic_energy(frame) == 9
    center.set_vel(frame, 4 * frame.y)
    assert p.kinetic_energy(frame) == 16
    assert p.parallel_axis(origin, frame) == 8 * (
        frame.y.outer(frame.y) + frame.z.outer(frame.z)
    )
