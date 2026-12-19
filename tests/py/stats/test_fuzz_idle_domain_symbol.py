"""Invalid domain symbols fail in the constructor, not in as_boolean."""

# Repository paths for directly executed tooling scripts.
import sys
from pathlib import Path

from compat_imports import import_compat

sys.path.insert(0, str(Path(__file__).resolve().parents[3]))
sys.path.insert(0, str(Path(__file__).resolve().parents[3] / "just"))


import importlib

import pytest
import sympy
import sympy_bela.sympy as sympy_bela
from _native_case_types import ST

from just.capi.gen_capi_native_tests import call


@pytest.fixture(params=["sympy", "sympy_bela"])
def module(request):
    return import_compat(request.param)


@pytest.mark.parametrize(
    "path",
    ["rv.SingleDomain", "crv.SingleContinuousDomain", "drv.SingleDiscreteDomain"],
)
@pytest.mark.parametrize("source", ["log(x)", "x + 1", "0"])
def test_single_domain_requires_a_symbol(module, path, source):
    home, name = path.split(".")
    constructor = getattr(
        importlib.import_module(f"{module.__name__}.stats.{home}"), name
    )
    with pytest.raises(AssertionError) as error:
        constructor(module.sympify(source), module.Interval(0, 0))
    assert str(error.value) == ""


@pytest.mark.parametrize(
    "path",
    ["rv.SingleDomain", "crv.SingleContinuousDomain", "drv.SingleDiscreteDomain"],
)
@pytest.mark.parametrize("dummy", [False, True])
def test_single_domain_accepts_symbol_and_dummy(module, path, dummy):
    home, name = path.split(".")
    constructor = getattr(
        importlib.import_module(f"{module.__name__}.stats.{home}"), name
    )
    symbol = (module.Dummy if dummy else module.Symbol)("x", real=True)
    assert constructor(symbol, module.Interval(0, 0)).symbol == symbol


def product(symbol):
    return ST(
        "stats.rv.ProductDomain",
        ST("stats.crv.SingleContinuousDomain", symbol, "Interval(0, 0)"),
        ST("stats.crv.SingleContinuousDomain", "y", "Interval(1, 2)"),
    )


def test_exact_idle_fuzz_case():
    args = [product("log(x)")]
    for module in (sympy, sympy_bela):
        with pytest.raises(AssertionError):
            call(module, "ProductDomain.as_boolean", args, {}, raise_errors=True)


def test_valid_singleton_product_is_unchanged(module):
    crv = importlib.import_module(f"{module.__name__}.stats.crv")
    rv = importlib.import_module(f"{module.__name__}.stats.rv")
    x, y = module.symbols("x y")
    domain = rv.ProductDomain(
        crv.SingleContinuousDomain(x, module.Interval(0, 0)),
        crv.SingleContinuousDomain(y, module.Interval(1, 2)),
    )
    assert domain.as_boolean() == module.And(
        module.Eq(x, 0), module.Le(1, y), module.Le(y, 2)
    )
