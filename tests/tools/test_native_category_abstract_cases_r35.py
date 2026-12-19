"""The catalog calls the declared abstract body, never a receiver override."""

import sys
from pathlib import Path
from types import SimpleNamespace

import pytest

sys.path.insert(0, str(Path(__file__).resolve().parents[2]))
sys.path.insert(0, str(Path(__file__).resolve().parents[2] / "just"))


@pytest.mark.parametrize("library", ["sympy", "sympy_bela"])
@pytest.mark.parametrize("method", ["hom", "all_morphisms"])
@pytest.mark.parametrize("receiver_kind", ["none", "integer", "override"])
def test_declared_abstract_body(library, method, receiver_kind):
    import just.capi.gen_capi_native_tests as generator

    def override(*args):
        pytest.fail("catalog dispatched to receiver override")

    receiver = {
        "none": None,
        "integer": 7,
        "override": SimpleNamespace(hom=override, all_morphisms=override),
    }[receiver_kind]
    args = [receiver, None, None] if method == "hom" else [receiver]
    message = (
        "hom-sets are not implemented in Category."
        if method == "hom"
        else "Obtaining the class of morphisms is not implemented in Category."
    )
    assert generator.call(__import__(library), f"Category.{method}", args, {}) == (
        "NotImplementedError",
        message,
    )
