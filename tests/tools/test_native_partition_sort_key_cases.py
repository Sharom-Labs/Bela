"""The catalog must exercise Partition's declared body on a duck receiver."""

import sys
from pathlib import Path

import pytest

sys.path.insert(0, str(Path(__file__).resolve().parents[2]))
sys.path.insert(0, str(Path(__file__).resolve().parents[2] / "just"))


@pytest.mark.parametrize("library", ["sympy", "sympy_bela"])
def test_declared_partition_sort_key(library):
    import just.capi.gen_capi_native_tests as generator

    class Receiver:
        members = (2, 1)
        size = 2
        rank = 0

        def sort_key(self, order=None):
            pytest.fail("catalog dispatched to receiver.sort_key")

    assert generator.call(
        __import__(library), "Partition.sort_key", [Receiver()], {}
    ).startswith("(")
