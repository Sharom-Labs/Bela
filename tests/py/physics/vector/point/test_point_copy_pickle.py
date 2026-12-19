"""Point copy, deepcopy and pickle, exercised on both implementations."""

import copy
import importlib
import pickle

import pytest


@pytest.fixture(params=["sympy", "sympy_bela"])
def vector(request):
    return importlib.import_module(f"{request.param}.physics.vector")


@pytest.mark.parametrize("protocol", range(6))
def test_pickle_preserves_graph_cycles_and_relation_aliases(vector, protocol):
    point, neighbor = vector.Point("P"), vector.Point("Q")
    point.set_pos(neighbor, 0)
    restored = pickle.loads(pickle.dumps(point, protocol=protocol))
    other = next(iter(restored._pos_dict))
    assert next(iter(other._pos_dict)) is restored
    assert restored.pos_from(other) == vector.Vector(0)
    assert restored.name == "P"
    assert other.name == "Q"


def test_copy_memo_preserves_cycles(vector):
    point, neighbor = vector.Point("P"), vector.Point("Q")
    point.set_pos(neighbor, 0)
    restored = copy.deepcopy(point)
    other = next(iter(restored._pos_dict))
    assert next(iter(other._pos_dict)) is restored
    assert other is not neighbor


def point_class(root):
    return importlib.import_module(root + ".physics.vector.point").Point


def display_outcome(fn):
    try:
        return "ok", fn()
    except (TypeError, AttributeError, NotImplementedError, pickle.PickleError) as exc:
        return type(exc).__name__, str(exc).replace("sympy_bela.", "sympy.")


@pytest.mark.parametrize("protocol", range(pickle.HIGHEST_PROTOCOL + 1))
def test_real_point_copy_and_pickle(protocol):
    def run(root):
        obj = point_class(root)("N")
        obj.extra = [obj]
        shallow, deep = copy.copy(obj), copy.deepcopy(obj)
        assert shallow.extra is obj.extra
        assert deep.extra is not obj.extra
        assert deep.extra[0] is deep
        before = (str(obj), repr(obj), str(shallow), repr(deep))
        restored = pickle.loads(pickle.dumps(obj, protocol=protocol))
        assert restored.extra[0] is restored
        return before, str(restored), repr(restored)

    expected = display_outcome(lambda: run("sympy"))
    if protocol >= 2:
        assert expected[0] == "ok"
    assert display_outcome(lambda: run("sympy_bela")) == expected
