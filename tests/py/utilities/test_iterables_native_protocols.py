"""Shared iterable kernels preserve expression args and rotation protocols."""

import importlib

import pytest
import sympy
import sympy_bela.sympy as sympy_bela


def test_flatten_custom_basic_uses_args():
    def run(lib):
        class MyOp(lib.Basic):
            pass

        flatten = importlib.import_module(f"{lib.__name__}.utilities.iterables").flatten
        return str(flatten([MyOp(lib.S(1), MyOp(lib.S(2), lib.S(3)))], cls=MyOp))

    assert run(sympy_bela) == run(sympy) == "[1, 2, 3]"


def result(call):
    try:
        return str(call())
    except (TypeError, ValueError) as exc:
        return type(exc).__name__, str(exc)


@pytest.mark.parametrize("name", ["rotate_left", "rotate_right", "rotations"])
@pytest.mark.parametrize("step", [None, 1.5, 0, -2, 2**100, -(2**100), [], {}])
@pytest.mark.parametrize("items", [[], [1, 2, 3]])
def test_rotation_remainder_before_slice_index(name, step, items):
    def run(lib):
        fn = getattr(
            importlib.import_module(f"{lib.__name__}.utilities.iterables"), name
        )
        value = fn(items, step)
        return list(value) if name == "rotations" else value

    expected = result(lambda: run(sympy))
    assert result(lambda: run(sympy_bela)) == expected


def test_rotations_invalid_step_is_deferred_until_resume():
    from sympy_bela.sympy.utilities.iterables import rotations

    it = rotations([1, 2, 3], dir=None)
    assert next(it) == [1, 2, 3]
    with pytest.raises(TypeError, match="unsupported operand type.*%"):
        next(it)


@pytest.mark.parametrize("name", ["rotate_left", "rotate_right", "rotations"])
@pytest.mark.parametrize("remainder", [-10, -1, 2, 10, 2**100])
def test_rotations_honor_modulo_protocol(name, remainder):
    class Step:
        def __mod__(self, divisor):
            assert divisor == 3
            return remainder

    def run(lib):
        fn = getattr(
            importlib.import_module(f"{lib.__name__}.utilities.iterables"), name
        )
        value = fn([1, 2, 3], Step())
        return list(value) if name == "rotations" else value

    assert run(sympy_bela) == run(sympy)


def iterables(lib):
    return importlib.import_module(f"{lib.__name__}.utilities.iterables")


def test_runs_interleaves_iteration_and_callback():
    observations = []
    for lib in (sympy, sympy_bela):

        def values():
            yield from (1, 3, 2, 4)

        observations.append(iterables(lib).runs(values(), lambda a, b: a > b))
    assert observations[0] == observations[1] == [[1, 3], [2, 4]]


@pytest.mark.parametrize(
    ("name", "args"), [("runs", ([1, 2],)), ("sift", ([1],)), ("capture", ())]
)
def test_callback_exception_identity(name, args):
    class Marker(Exception):
        pass

    for lib in (sympy, sympy_bela):
        error = Marker("retained callback")

        def fail(*_, error=error):
            raise error

        with pytest.raises(Marker) as caught:
            getattr(iterables(lib), name)(*args, fail)
        assert caught.value is error


def test_uniq_validation_is_lazy_and_mutation_finishes_generator():
    generator = iterables(sympy_bela).uniq(7)
    with pytest.raises(TypeError, match="not iterable"):
        next(generator)
    with pytest.raises(StopIteration):
        next(generator)
    for lib in (sympy, sympy_bela):
        values = [1, 2, 3]
        generator = iterables(lib).uniq(values)
        assert next(generator) == 1
        values.append(4)
        with pytest.raises(RuntimeError, match="sequence changed size"):
            next(generator)
        with pytest.raises(StopIteration):
            next(generator)
