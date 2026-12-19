"""The abstract PathwayBase protocol against live SymPy: unbound to_loads
errors, ABC metadata and a concrete LinearPathway."""

import importlib

import pytest


def mechanics(lib):
    return importlib.import_module(f"{lib}.physics.mechanics")


def outcome(fn):
    try:
        return "value", fn()
    except Exception as error:  # noqa: BLE001 - exact source diagnostics
        return type(error).__name__, str(error)


@pytest.mark.parametrize(
    ("args", "kwargs"),
    [
        ([], {}),
        ([None], {}),
        ([None] * 3, {}),
        ([None] * 2, {"force": 1}),
        ([None] * 2, {"unexpected": 1}),
        ([], {"self": [], "force": {}}),
    ],
)
def test_binding(args, kwargs):
    def run(lib):
        return mechanics(lib).PathwayBase.to_loads(*args, **kwargs)

    assert outcome(lambda: run("sympy_bela")) == outcome(lambda: run("sympy"))


def test_abc_and_concrete_override():
    def run(lib):
        m = mechanics(lib)
        assert m.PathwayBase.__abstractmethods__ == {
            "length",
            "extension_velocity",
            "to_loads",
        }
        p, q = m.Point("p"), m.Point("q")
        frame = m.ReferenceFrame("N")
        q.set_pos(p, frame.x)
        path = m.LinearPathway(p, q)
        assert str(path.length) == "1"
        assert len(path.to_loads(2)) == 2
        assert m.PathwayBase.to_loads(path, path.attachments) is None
        return outcome(lambda: m.PathwayBase(p, q))

    assert run("sympy_bela") == run("sympy")
