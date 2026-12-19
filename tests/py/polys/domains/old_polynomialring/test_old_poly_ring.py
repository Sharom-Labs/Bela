"""Old polynomial rings/fields: domain calls, raw coefficients and nested-domain errors match SymPy."""

import importlib
import inspect

import pytest
from compat_imports import import_compat


@pytest.mark.parametrize("backend", ["sympy", "sympy_bela"])
def test_real_domain_calls(backend):
    lib = import_compat(backend)
    assert lib.ZZ(3) == 3
    assert lib.QQ(1, 2) == lib.QQ.one / lib.QQ(2)
    x = lib.Symbol("x")
    field = lib.QQ.old_frac_field(x)
    fraction = field(([1, 1], [1, -1]))
    assert str(field.to_sympy(fraction)) == "(x + 1)/(x - 1)"


def test_public_signature_and_table():
    from sympy.polys.domains.domain import Domain as Reference
    from sympy_bela.sympy.polys.domains.domain import Domain

    assert inspect.signature(Domain.__call__) == inspect.signature(Reference.__call__)


@pytest.mark.parametrize("lib", ["sympy", "sympy_bela"])
def test_constructor_keeps_raw_coefficient_kinds(lib):
    top = import_compat(lib)
    module = importlib.import_module(f"{lib}.polys.domains.old_polynomialring")
    polyclasses = importlib.import_module(f"{lib}.polys.polyclasses")
    ring = top.QQ.old_poly_ring(top.Symbol("x"))
    assert ring.dtype is polyclasses.DMP
    result = module.PolynomialRingBase.new(ring, [1, 2])
    assert all(type(value) is int for value in result.to_list())
    assert result.dom == top.QQ
    assert result.lev == 0


@pytest.mark.parametrize("lib", ["sympy", "sympy_bela"])
def test_nested_domain_rejection(lib):
    module = importlib.import_module(f"{lib}.polys.domains.old_polynomialring")

    for name in ("poly_ring", "frac_field"):
        with pytest.raises(NotImplementedError) as error:
            getattr(module.PolynomialRingBase, name)(None, object())
        assert error.value.args == ("nested domains not allowed",)
