"""Rotation matrices retain source arithmetic, truth and iterator protocols."""

import inspect

import pytest
import sympy
import sympy_bela.sympy as sympy_bela


def test_shared_descriptor():
    assert str(inspect.signature(sympy_bela.Quaternion.to_rotation_matrix)) == str(
        inspect.signature(sympy.Quaternion.to_rotation_matrix)
    )


@pytest.mark.parametrize("lib", [sympy, sympy_bela])
@pytest.mark.parametrize("homogeneous", [True, False])
def test_fixed_norm_and_translation(lib, homogeneous):
    q = lib.Quaternion(1, 2, 2, 0, norm=3)
    rotation = q.to_rotation_matrix(homogeneous=homogeneous)
    translated = q.to_rotation_matrix([1, 2, 3], homogeneous)
    assert rotation.shape == (3, 3)
    assert translated[:3, :3] == rotation
    assert translated[:3, 3] == lib.Matrix([1, 2, 3]) - rotation * lib.Matrix([1, 2, 3])
    assert list(translated[3, :]) == [0, 0, 0, 1]
    assert q._norm == 3
    assert type(rotation) is lib.MutableDenseMatrix


@pytest.mark.parametrize("lib", [sympy, sympy_bela])
def test_iterator_unpack_stops_after_four(lib):
    seen = []

    def point():
        for i in range(5):
            seen.append(i)
            yield i

    with pytest.raises(ValueError, match="too many values to unpack"):
        lib.Quaternion(1, 0, 0, 0).to_rotation_matrix(point())
    assert seen == [0, 1, 2, 3]


@pytest.mark.parametrize("lib", [sympy, sympy_bela])
def test_false_point_does_not_iterate(lib):
    class Point:
        def __bool__(self):
            return False

        def __iter__(self):
            raise AssertionError("false point was iterated")

    assert lib.Quaternion(1, 0, 0, 0).to_rotation_matrix(Point()) == lib.eye(3)


@pytest.mark.parametrize("lib", [sympy, sympy_bela])
def test_iterator_type_error_is_not_reclassified(lib):
    error = TypeError("iterator failed")
    seen = []

    class Point:
        def __iter__(self):
            seen.append("iterate")
            raise error

    with pytest.raises(TypeError) as caught:
        lib.Quaternion(1, 0, 0, 0).to_rotation_matrix(Point())
    assert caught.value is error
    assert seen == ["iterate"]
