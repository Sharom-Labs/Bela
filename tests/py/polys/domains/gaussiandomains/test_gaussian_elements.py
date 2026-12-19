"""Gaussian elements: printing and numeric protocols match SymPy."""

import importlib
import inspect

import pytest
import sympy
import sympy_bela.sympy as sympy_bela


@pytest.mark.parametrize("name", ["__repr__", "__str__"])
def test_table_and_signature(name):
    actual = getattr(
        importlib.import_module("sympy_bela.sympy.polys.domains.gaussiandomains").GaussianElement,
        name,
    )
    expected = getattr(
        importlib.import_module("sympy.polys.domains.gaussiandomains").GaussianElement,
        name,
    )
    assert str(inspect.signature(actual)) == str(inspect.signature(expected))


@pytest.mark.parametrize("domain", ["ZZ_I", "QQ_I"])
@pytest.mark.parametrize(
    "value", ["0", "-I", "2+3*I", "-2-3*I", "123456789012345678901+I", "1/3+2*I/7"]
)
def test_elements_match(domain, value):
    if domain == "ZZ_I" and "/" in value:
        return
    actual = getattr(sympy_bela, domain).from_sympy(sympy_bela.sympify(value))
    expected = getattr(sympy, domain).from_sympy(sympy.sympify(value))
    assert repr(actual) == repr(expected)
    assert str(actual) == str(expected)


@pytest.mark.parametrize("lib", [sympy, sympy_bela], ids=lambda lib: lib.__name__)
@pytest.mark.parametrize("domain", ["ZZ_I", "QQ_I"])
def test_positive_identity_and_numeric_protocols(lib, domain):
    k = getattr(lib, domain)
    for x, y in [(0, 0), (0, 2), (3, 0), (-2, 3)]:
        value = k(x, y)
        assert +value is value
        assert bool(value) is bool(x or y)
        assert hash(value) == hash((value.x, value.y))
