"""Polyhedron rotation, reset and copies against SymPy."""

import importlib
import inspect

import pytest
from sympy.combinatorics.polyhedron import cube as source_cube
from sympy_bela.sympy.combinatorics.polyhedron import cube


def owner(root):
    return importlib.import_module(root + ".combinatorics.polyhedron")


@pytest.mark.parametrize("name", ["rotate", "reset"])
def test_signature(name):
    actual, reference = (
        getattr(owner(root).Polyhedron, name) for root in ("sympy_bela", "sympy")
    )
    assert inspect.signature(actual) == inspect.signature(reference)
    assert not inspect.isfunction(actual)


@pytest.mark.parametrize(
    "solid", ["tetrahedron", "cube", "octahedron", "dodecahedron", "icosahedron"]
)
@pytest.mark.parametrize("index", [0, -1])
def test_solids(solid, index):
    def run(root):
        obj = getattr(owner(root), solid).copy()
        assert obj.rotate(index) is None
        return str(obj.corners), obj.array_form

    assert run("sympy_bela") == run("sympy")


@pytest.mark.parametrize("size", [0, 1, 7, 8, 9])
def test_permutation_size(size):
    def run(root):
        module = owner(root)
        obj = module.cube.copy()
        before = obj.corners
        try:
            obj.rotate(module.Perm(list(range(size))))
            return str(obj.corners)
        except ValueError as error:
            assert obj.corners == before
            return type(error).__name__, str(error)

    assert run("sympy_bela") == run("sympy")


@pytest.mark.parametrize("receiver", [None, 1, []])
def test_bad_receiver(receiver):
    def run(root):
        try:
            owner(root).Polyhedron.rotate(receiver, 0)
        except AttributeError as error:
            return type(error).__name__, str(error)
        pytest.fail("invalid receiver accepted")

    assert run("sympy_bela") == run("sympy")


@pytest.mark.parametrize(
    "name", ["tetrahedron", "cube", "octahedron", "dodecahedron", "icosahedron"]
)
def test_reset_rotated_polyhedron(name):
    def run(root):
        obj = getattr(owner(root), name).copy()
        original = tuple(obj.corners)
        obj.rotate(0)
        assert obj.reset() is None
        assert tuple(obj.corners) == original
        # Source stores the symbolic Tuple, not a freshly copied Python tuple.
        return type(obj._corners).__name__, str(obj.corners), obj.array_form

    assert run("sympy_bela") == run("sympy")


@pytest.mark.parametrize(
    "args,kwargs", [([], {}), ([None, None], {}), ([], {"other": 1})]
)
def test_reset_binding(args, kwargs):
    def run(root):
        try:
            owner(root).Polyhedron.reset(*args, **kwargs)
        except TypeError as error:
            return type(error).__name__, str(error)
        pytest.fail("invalid arguments accepted")

    assert run("sympy_bela") == run("sympy")


def test_polyhedron_rotation_and_copy():
    expected, actual = source_cube.copy(), cube.copy()
    assert actual.array_form == expected.array_form
    assert str(actual.edges) == str(expected.edges)
    for i in (0, 1, 2):
        expected.rotate(i)
        actual.rotate(i)
        assert actual.array_form == expected.array_form
    actual.reset()
    assert actual.array_form == list(range(actual.size))
    assert cube.array_form == list(range(cube.size))
