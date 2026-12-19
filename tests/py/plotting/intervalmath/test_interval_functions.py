"""Interval results keep their class, endpoints, validity and input ownership."""

import importlib

import pytest
import sympy
import sympy_bela.sympy as sympy_bela

NAMES = (
    "Abs",
    "acos",
    "asin",
    "atan",
    "ceil",
    "exp",
    "floor",
    "log",
    "log10",
    "sinh",
    "sin",
    "cos",
    "sqrt",
    "acosh",
    "atanh",
    "cosh",
)


def module(lib):
    return importlib.import_module(f"{lib.__name__}.plotting.intervalmath.lib_interval")


def compare(actual, expected, interval):
    assert isinstance(actual, interval)
    assert actual.start == pytest.approx(expected.start, nan_ok=True)
    assert actual.end == pytest.approx(expected.end, nan_ok=True)
    assert actual.is_valid is expected.is_valid


@pytest.mark.parametrize("name", NAMES)
@pytest.mark.parametrize("valid", (True, False, None))
def test_interval_fields_and_identity(name, valid):
    ours, reference = module(sympy_bela), module(sympy)
    source = ours.interval(-0.5, 1, is_valid=valid)
    expected = getattr(reference, name)(reference.interval(-0.5, 1, is_valid=valid))
    actual = getattr(ours, name)(source)
    compare(actual, expected, ours.interval)
    assert (source.start, source.end, source.is_valid) == (-0.5, 1, valid)


@pytest.mark.parametrize("name", NAMES)
@pytest.mark.parametrize("value", (-1, 0, 0.5, 1, True, False))
def test_numeric_fields(name, value):
    ours, reference = module(sympy_bela), module(sympy)
    expected = getattr(reference, name)(value)
    compare(getattr(ours, name)(value), expected, ours.interval)


@pytest.mark.parametrize("name", NAMES)
def test_unsupported_types(name):
    ours = module(sympy_bela)
    for bad in ("x", sympy_bela.Symbol("x"), sympy_bela.Integer(1), [], None):
        if name in ("asin", "acos"):
            assert getattr(ours, name)(bad) is None
        elif name in ("ceil", "floor", "acosh", "atanh"):
            assert getattr(ours, name)(bad) is NotImplementedError
        else:
            with pytest.raises(NotImplementedError, match="^$"):
                getattr(ours, name)(bad)


@pytest.mark.parametrize("name", NAMES)
def test_numeric_subclass(name):
    class Number(float):
        pass

    ours, reference = module(sympy_bela), module(sympy)
    compare(
        getattr(ours, name)(Number(0.5)),
        getattr(reference, name)(Number(0.5)),
        ours.interval,
    )
