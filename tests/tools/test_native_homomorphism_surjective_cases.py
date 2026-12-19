"""The catalog must invoke the declared body rather than a duck override."""

import sys
from pathlib import Path
from types import SimpleNamespace

import pytest

sys.path.insert(0, str(Path(__file__).resolve().parents[2]))
sys.path.insert(0, str(Path(__file__).resolve().parents[2] / "just"))


@pytest.mark.parametrize("library", ["sympy", "sympy_bela"])
def test_declared_surjective_body(library):
    import just.capi.gen_capi_native_tests as generator

    class Receiver:
        def __init__(self):
            self.codomain = SimpleNamespace(order=lambda: 2)

        def image(self):
            return SimpleNamespace(order=lambda: 2)

        def is_surjective(self):
            pytest.fail("catalog dispatched to receiver override")

    assert (
        generator.call(
            __import__(library), "GroupHomomorphism.is_surjective", [Receiver()], {}
        )
        == "True"
    )
