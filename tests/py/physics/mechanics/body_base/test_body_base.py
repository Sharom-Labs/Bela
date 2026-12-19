"""The abstract BodyBase protocol against live SymPy: unbound display and
abstract methods, ABC metadata, and Particle state through copy and pickle."""

import copy
import importlib
import pickle
from types import SimpleNamespace

import pytest

METHODS = [
    ("angular_momentum", 3),
    ("kinetic_energy", 2),
    ("linear_momentum", 2),
    ("parallel_axis", 3),
]


def base(root):
    return importlib.import_module(root + ".physics.mechanics.body_base").BodyBase


def outcome(f):
    try:
        return ("ok", f())
    except Exception as exc:  # noqa: BLE001 - compare the source error
        return (type(exc).__name__, str(exc).replace("sympy_bela.", "sympy."))


@pytest.mark.parametrize("method", ["__str__", "__repr__"])
@pytest.mark.parametrize(
    "args,kwargs",
    [([receiver], {}) for receiver in (None, 42, "text", [], {}, (1,))]
    + [([], {}), ([None, 1], {}), ([None], {"unexpected": 1})],
)
def test_primitive_receivers(method, args, kwargs):
    assert outcome(lambda: getattr(base("sympy_bela"), method)(*args, **kwargs)) == outcome(
        lambda: getattr(base("sympy"), method)(*args, **kwargs)
    )


@pytest.mark.parametrize("method", ["__str__", "__repr__"])
@pytest.mark.parametrize("name", ["body", 42, None, ["mutable"]])
def test_unbound_raw_values(method, name):
    obj = SimpleNamespace(name=name, masscenter=[1, 2], mass={"m": 3})
    expected = getattr(base("sympy"), method)(obj)
    actual = getattr(base("sympy_bela"), method)(obj)
    assert actual == expected


@pytest.mark.parametrize("protocol", range(pickle.HIGHEST_PROTOCOL + 1))
def test_real_particle_state_and_lifecycle(protocol):
    def run(root):
        M = importlib.import_module(root + ".physics.mechanics")
        body = M.Particle("P")
        for method, arity in METHODS:
            assert (
                getattr(base(root), method)(body, *([body.points] * (arity - 1)))
                is None
            )
        expected = (str(body), repr(body), base(root).__repr__(body))
        shallow, deep = copy.copy(body), copy.deepcopy(body)
        restored = pickle.loads(pickle.dumps(body, protocol))
        return (
            expected,
            str(restored),
            repr(restored),
            str(restored.masscenter),
            str(restored.mass),
            repr(shallow),
            repr(deep),
        )

    expected = outcome(lambda: run("sympy"))
    if protocol >= 2:
        assert expected[0] == "ok"
    assert outcome(lambda: run("sympy_bela")) == expected


@pytest.mark.parametrize(("method", "arity"), METHODS)
@pytest.mark.parametrize(
    "variant", ["missing", "excess", "duplicate", "keyword", "valid_keywords"]
)
def test_binding_matches_source(method, arity, variant):
    def run(lib):
        args = [None] * arity
        kwargs = {}
        if variant == "missing":
            args.pop()
        elif variant == "excess":
            args.append(None)
        elif variant == "duplicate":
            kwargs["frame"] = None
        elif variant == "keyword":
            kwargs["unexpected"] = None
        else:
            args = []
            kwargs = {"self": [], "frame": {}}
            if arity == 3:
                kwargs["point"] = []
        return getattr(base(lib), method)(*args, **kwargs)

    assert outcome(lambda: run("sympy_bela")) == outcome(lambda: run("sympy"))


def test_abc_metadata_and_concrete_overrides():
    def run(lib):
        cls = base(lib)
        mechanics = importlib.import_module(f"{lib}.physics.mechanics")
        p = mechanics.Particle("p")
        assert cls.__abstractmethods__ == {m for m, _ in METHODS}
        frame = mechanics.ReferenceFrame("N")
        p.masscenter.set_vel(frame, 0)
        assert p.kinetic_energy(frame) == 0
        return outcome(lambda: cls("body")), str(p), str(p.mass)

    assert run("sympy_bela") == run("sympy")
