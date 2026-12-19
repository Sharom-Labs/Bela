"""Interval power and constructor arithmetic: float powers, NaN and signed
zero endpoints, unsupported operands."""

import math

import pytest
from sympy_bela.sympy.plotting.intervalmath import interval


def fields(value):
    return value.start, value.end, value.is_valid


def test_float_powers():
    assert fields(interval(1, 3) ** 1.5) == (1.0, 3.0**1.5, True)
    assert fields(interval(-2, 3) ** -2.0) == (-math.inf, math.inf, None)


@pytest.mark.parametrize(
    "a,b,start,end",
    (
        (math.nan, 1.0, "0x1.0000000000000p+0", "nan"),
        (1.0, math.nan, "nan", "0x1.0000000000000p+0"),
        (-0.0, 0.0, "0x0.0p+0", "-0x0.0p+0"),
        (0.0, -0.0, "-0x0.0p+0", "0x0.0p+0"),
        (math.inf, -math.inf, "-inf", "inf"),
    ),
)
def test_primitive_constructor_keeps_nan_and_signed_zero(a, b, start, end):
    actual = interval(a, b)
    assert (actual.start.hex(), actual.end.hex(), actual.is_valid) == (start, end, True)


def test_float_subclass_endpoints_are_sorted():
    class Endpoint(float):
        pass

    assert fields(interval(Endpoint(2), Endpoint(1))) == (1.0, 2.0, True)


def test_unsupported_types_remain_not_implemented():
    from sympy_bela.sympy import Float, Integer

    source = interval(1, 2)
    for other in ("x", Integer(1), Float(0.5), [], None):
        assert source.__pow__(other) is NotImplemented
        assert source.__rpow__(other) is NotImplemented


def test_invalid_power_stays_invalid():
    source = interval(-2, 3, is_valid=False)
    assert fields(source**2) == fields(source)


def test_fractional_power_of_mixed_sign_interval():
    result = interval(-2, 3) ** 0.5
    assert fields(result) == (0.0, math.sqrt(3), None)
