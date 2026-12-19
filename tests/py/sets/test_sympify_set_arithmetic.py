"""String sympification of set arithmetic (table-fuzzer finding,
docs/notes/fuzz-table-2026-11-17.md): `Set.__add__`, `__sub__`, `__mul__`
and `__pow__` apply, other operators raise Python's errors."""

import pytest
import sympy
import sympy_bela.sympy as sympy_bela

SOURCES = [
    "EmptySet**2",
    "Interval(0,1)**2",
    "FiniteSet(1,2)**0",
    "Interval(0,1)+Interval(2,3)",
    "Interval(0,1)*Interval(2,3)",
    "Interval(0,1)-Interval(0,S(1)/2)",
    "-Interval(0,1)",
    "Interval(0,1)/2",
    "Interval(0,1)+1",
    "EmptySet**x",
    "EmptySet**-1",
]


def outcome(lib, source):
    try:
        return repr(lib.sympify(source))
    except Exception as e:  # noqa: BLE001 - the exception type is compared
        return type(e).__name__


@pytest.mark.parametrize("source", SOURCES)
def test_sympify_set_arithmetic(source):
    assert outcome(sympy_bela, source) == outcome(sympy, source)


def test_set_power_is_a_set():
    assert sympy_bela.sympify("EmptySet**2").is_subset(sympy_bela.Interval(1, 3))
