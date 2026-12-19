"""Retain the installed typed constructor's errors, distinct from factories."""

import pytest
from sympy_bela.sympy.polys.fields import FracField
from sympy_bela.sympy.polys.rings import PolyRing


@pytest.mark.parametrize("constructor", [PolyRing, FracField])
def test_unsupported_numeric_domain(constructor):
    with pytest.raises(NotImplementedError, match="^domain 5 is not supported$"):
        constructor("x", 5)


@pytest.mark.parametrize("name", ["ring", "xring", "vring", "field", "xfield", "vfield"])
def test_factories_keep_their_distinct_domain_error(name):
    import importlib

    from sympy_bela.sympy.polys.polyerrors import OptionError

    module = importlib.import_module(
        "sympy_bela.polys.fields" if "field" in name else "sympy_bela.polys.rings"
    )
    message = "expected a valid domain specification, got 5"
    with pytest.raises(OptionError, match=f"^{message}$"):
        getattr(module, name)("x", 5)
