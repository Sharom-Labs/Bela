"""Catalog dispatch must invoke the declared borrowed rotation body."""

import sys
from pathlib import Path
from types import SimpleNamespace

import pytest

sys.path.insert(0, str(Path(__file__).resolve().parents[2]))
sys.path.insert(0, str(Path(__file__).resolve().parents[2] / "just"))


@pytest.mark.parametrize("library", ["sympy", "sympy_bela"])
def test_declared_rotate_body(library):
    import just.capi.gen_capi_native_tests as generator

    class Receiver:
        def __init__(self):
            self.corners = [10, 20]
            self.pgroup = [SimpleNamespace(array_form=[1, 0])]

        def rotate(self, perm):
            pytest.fail("catalog dispatched to receiver.rotate")

    receiver = Receiver()
    assert (
        generator.call(__import__(library), "Polyhedron.rotate", [receiver, 0], {})
        == "None"
    )
    assert receiver._corners == (20, 10)
