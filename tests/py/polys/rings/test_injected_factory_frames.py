"""Injected factories retain a logical caller frame at the runtime boundary."""

import importlib

import pytest
from compat_imports import import_compat


@pytest.mark.parametrize("library", ["sympy_bela", "sympy"])
@pytest.mark.parametrize("factory", ["vring", "vfield"])
def test_factory_injects_into_actual_call_site(library, factory):
    module = importlib.import_module(
        library + ".polys." + ("rings" if factory == "vring" else "fields")
    )
    lib = import_compat(library)
    namespace = {"factory": getattr(module, factory), "QQ": lib.QQ}
    exec("owner = factory('injected_a,injected_b', QQ)", namespace)
    assert namespace["injected_a"] is namespace["owner"].gens[0]
    assert namespace["injected_b"] is namespace["owner"].gens[1]
