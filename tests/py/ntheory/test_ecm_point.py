"""Montgomery points against live SymPy, with raw callback values."""

import copy
import importlib
import inspect
import pickle

import pytest

native = importlib.import_module("sympy_bela.sympy.ntheory.ecm")
reference = importlib.import_module("sympy.ntheory.ecm")


@pytest.mark.parametrize("name", ["__init__", "__eq__", "add", "double", "mont_ladder"])
def test_public_descriptor_names(name):
    descriptor = native.Point.__dict__[name]
    source = reference.Point.__dict__[name]
    assert descriptor.__name__ == source.__name__
    assert descriptor.__qualname__ == source.__qualname__ == f"Point.{name}"
    assert str(inspect.signature(descriptor)) == str(inspect.signature(source))


def coords(p):
    return p.x_cord, p.z_cord, p.a_24, p.mod


@pytest.mark.parametrize("k", [0, 1, 2, 3, 4, 13, -1, -3, True])
def test_ladder_matches_source_including_aliases(k):
    a = native.Point(11, 16, 7, 29)
    b = reference.Point(11, 16, 7, 29)
    left, right = a.mont_ladder(k), b.mont_ladder(k)
    assert coords(left) == coords(right)
    assert (left is a) == (right is b)
    assert coords(a.double()) == coords(b.double())
    assert coords(a.double().add(a, a)) == coords(b.double().add(b, b))


def test_attributes_copy_and_pickle():
    p = native.Point(11, 16, 7, 29)
    extra = [p]
    p.extra = extra
    p.mod = 31
    assert p.double().mod == 31
    shallow = copy.copy(p)
    assert shallow.extra is extra
    for result in [
        copy.deepcopy(p),
        *(pickle.loads(pickle.dumps(p, protocol)) for protocol in range(6)),
    ]:
        assert result.extra[0] is result
        assert result.extra is not extra
        assert coords(result) == coords(p)
    with pytest.raises(TypeError, match="unhashable type: 'Point'"):
        hash(p)


@pytest.mark.parametrize(
    "method,args", [("double", ()), ("add", (None, None)), ("mont_ladder", (1.5,))]
)
def test_errors_match_source(method, args):
    def exercise(lib):
        p = lib.Point(11.0, 16, 7, 29)
        try:
            getattr(p, method)(*args)
        except (TypeError, AttributeError) as exc:
            return type(exc).__name__, str(exc), p.__dict__
        raise AssertionError("expected error")

    assert exercise(native) == exercise(reference)


def test_class_namespace_remains_distinct():
    from sympy_bela.sympy import Point as GeometryPoint

    assert GeometryPoint(1, 2).x == 1
    p = native.Point(11, 16, 7, 29)
    assert type(p).__name__ == "Point"
    assert not isinstance(p, GeometryPoint)


def test_float_modulus_reports_integer_conversion_overflow():
    def exercise(lib):
        p = lib.Point(10**400, 1, 7, 29.0)
        try:
            p.add(p, p)
        except OverflowError as exc:
            return type(exc).__name__, str(exc)
        raise AssertionError("expected overflow")

    assert (
        exercise(native)
        == exercise(reference)
        == ("OverflowError", "int too large to convert to float")
    )
