"""A duck override must not replace the declared source predicate in the catalog."""

import sys
from pathlib import Path

import pytest

sys.path.insert(0, str(Path(__file__).resolve().parents[2]))
sys.path.insert(0, str(Path(__file__).resolve().parents[2] / "just"))


@pytest.mark.parametrize("library", ["sympy", "sympy_bela"])
def test_declared_isomorphism_body(library):
    import just.capi.gen_capi_native_tests as generator

    class Receiver:
        def is_injective(self):
            return False

        def is_surjective(self):
            pytest.fail("predicate did not short-circuit")

        def is_isomorphism(self):
            pytest.fail("catalog dispatched to receiver.is_isomorphism")

    assert (
        generator.call(
            __import__(library), "GroupHomomorphism.is_isomorphism", [Receiver()], {}
        )
        == "False"
    )
