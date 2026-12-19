"""sathandlers quantifiers: empty arguments and unsympified facts."""

from types import SimpleNamespace

import pytest
import sympy_bela.sympy as s
from sympy_bela.sympy.assumptions.sathandlers import allargs, anyarg, exactlyonearg


@pytest.mark.parametrize(
    "operation,expected",
    [(allargs, s.true), (anyarg, s.false), (exactlyonearg, s.false)],
)
def test_empty_args_does_not_read_invalid_fact(operation, expected):
    assert operation(object(), None, SimpleNamespace(args=())) is expected


@pytest.mark.parametrize("operation", [allargs, anyarg, exactlyonearg])
def test_unsympified_boolean_fact_is_an_attribute_error(operation):
    x, y = s.symbols("x y")
    with pytest.raises(AttributeError, match="'bool' object has no attribute 'subs'"):
        operation(x, True, x * y)
