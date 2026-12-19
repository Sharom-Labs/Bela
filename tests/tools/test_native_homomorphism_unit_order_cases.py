"""Catalog dispatch must invoke each declared borrowed predicate body."""

import sys
from pathlib import Path
from types import SimpleNamespace

import pytest

sys.path.insert(0, str(Path(__file__).resolve().parents[2]))
sys.path.insert(0, str(Path(__file__).resolve().parents[2] / "just"))


@pytest.mark.parametrize("library", ["sympy", "sympy_bela"])
@pytest.mark.parametrize(
    "name,field", [("is_injective", "kernel"), ("is_trivial", "image")]
)
def test_declared_unit_order_body(library, name, field):
    import just.capi.gen_capi_native_tests as generator

    def wrong(self):
        pytest.fail("catalog dispatched to receiver override")

    receiver = type("Receiver", (), {name: wrong})()
    setattr(receiver, field, lambda: SimpleNamespace(order=lambda: 1))
    assert (
        generator.call(__import__(library), f"GroupHomomorphism.{name}", [receiver], {})
        == "True"
    )
