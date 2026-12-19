"""Dense structural helpers must preserve coefficients, aliases and truth hooks."""

import importlib

import pytest
import sympy_bela.sympy as sympy_bela
from sympy_bela.sympy.polys.densebasic import (
    dmp_copy,
    dmp_degree,
    dmp_degree_in,
    dmp_zero_p,
    dup_copy,
    dup_degree,
)


class Coefficient:
    def __init__(self, value):
        self.value = value
        self.calls = 0

    def __bool__(self):
        self.calls += 1
        return bool(self.value)


@pytest.mark.parametrize("container", [list, tuple])
def test_copy_only_copies_containers(container):
    a, b = Coefficient(1), Coefficient(2)
    source = container([a, b, a])
    copied = dup_copy(source)
    assert type(copied) is list
    assert copied is not source
    assert copied[0] is copied[2] is a
    assert copied[1] is b
    nested = [source, source]
    result = dmp_copy(nested, 1)
    assert result[0] is not result[1]
    assert result[0] is not source
    assert result[1][0] is a
    result[0][0] = 7
    assert result[1][0] is a and source[0] is a


STRIPS = [("densebasic", "dup_strip"), ("galoistools", "gf_strip")]


@pytest.mark.parametrize("package", ["sympy_bela", "sympy"])
@pytest.mark.parametrize("container", [list, tuple])
@pytest.mark.parametrize("module,name", STRIPS)
def test_strip_preserves_identity_and_kept_references(container, package, module, name):
    strip = getattr(importlib.import_module(f"{package}.polys.{module}"), name)
    z, a, b = Coefficient(0), Coefficient(1), Coefficient(2)
    source = container([a, b])
    assert strip(source) is source
    source = container([z, z, a, b])
    result = strip(source)
    assert type(result) is container
    assert result[0] is a and result[1] is b
    empty = container([])
    assert strip(empty) is empty
    assert strip(container([0] * 1024)) == container([])


@pytest.mark.parametrize("package", ["sympy_bela", "sympy"])
@pytest.mark.parametrize("module,name", STRIPS)
def test_strip_propagates_coefficient_errors(package, module, name):
    strip = getattr(importlib.import_module(f"{package}.polys.{module}"), name)

    class Invalid:
        def __bool__(self):
            raise ValueError("coefficient truth failed")

    with pytest.raises(ValueError, match="coefficient truth failed"):
        strip([Invalid(), 1])
    with pytest.raises(ValueError, match="coefficient truth failed"):
        strip([0, Invalid()])


@pytest.mark.parametrize("container", [list, tuple])
@pytest.mark.parametrize("level", range(5))
def test_degree_and_zero_metadata(container, level):
    polynomial = container([1] * 1024)
    assert dup_degree(polynomial) == 1023
    empty = container([])
    for _ in range(level):
        polynomial = container([polynomial] * 3)
        empty = container([empty])
    expected = 1023 if level == 0 else 2
    assert dmp_degree(polynomial, level) == expected
    assert dmp_degree_in(polynomial, 0, level) == expected
    assert dmp_zero_p(polynomial, level) is False
    assert dmp_zero_p(empty, level) is True
    assert dmp_degree(empty, level) == -sympy_bela.oo


def test_copy_list_subclass_still_returns_plain_fresh_lists():
    class Coefficients(list):
        pass

    source = Coefficients([object(), object()])
    result = dup_copy(source)
    assert type(result) is list and result is not source
    assert result[0] is source[0]
    nested = dmp_copy([source], 1)
    assert type(nested) is list and type(nested[0]) is list
