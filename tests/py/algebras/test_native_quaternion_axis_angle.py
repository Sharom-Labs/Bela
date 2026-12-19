"""Source callback, iteration and subclass behavior of axis-angle rotations."""

import inspect

import pytest
import sympy
import sympy_bela.sympy as sympy_bela


def test_descriptor():
    assert str(inspect.signature(sympy_bela.Quaternion.from_axis_angle)) == str(
        inspect.signature(sympy.Quaternion.from_axis_angle)
    )


@pytest.mark.parametrize("lib", [sympy, sympy_bela])
def test_subclass_factory(lib):
    class Rotation(lib.Quaternion):
        pass

    result = Rotation.from_axis_angle((1, 0, 0), lib.pi)
    assert type(result) is Rotation
    assert result.args == (0, 1, 0, 0)


@pytest.mark.parametrize("lib", [sympy, sympy_bela])
def test_iterable_consumption_is_bounded(lib):
    seen = []

    def axis():
        for i in range(100):
            seen.append(i)
            yield i

    with pytest.raises(ValueError, match="too many values to unpack"):
        lib.Quaternion.from_axis_angle(axis(), 0)
    assert seen == [0, 1, 2, 3]
