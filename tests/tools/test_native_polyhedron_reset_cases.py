"""The catalog must call the declared reset body, not a duck's override."""

import sys
from pathlib import Path

import pytest

sys.path.insert(0, str(Path(__file__).resolve().parents[2]))
sys.path.insert(0, str(Path(__file__).resolve().parents[2] / "just"))


@pytest.mark.parametrize("library", ["sympy", "sympy_bela"])
def test_declared_reset_body(library):
    import just.capi.gen_capi_native_tests as generator

    corners = []

    class Receiver:
        args = (corners,)

        def reset(self):
            pytest.fail("catalog dispatched to receiver.reset")

    receiver = Receiver()
    assert (
        generator.call(__import__(library), "Polyhedron.reset", [receiver], {})
        == "None"
    )
    assert receiver._corners is corners
