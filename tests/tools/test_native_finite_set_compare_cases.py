"""Parity cases call FiniteSet's declared body, even for scalar receivers."""

import sys
from pathlib import Path

import pytest

sys.path.insert(0, str(Path(__file__).resolve().parents[2]))
sys.path.insert(0, str(Path(__file__).resolve().parents[2] / "just"))


@pytest.mark.parametrize("library", ["sympy", "sympy_bela"])
@pytest.mark.parametrize(
    "args,expected",
    [
        ([1, 3], "-2"),
        ([-1, 0], "-2"),
        ([1.5, 2], str(hash(1.5) - hash(2))),
        ([[], 1], ("TypeError", "unhashable type: 'list'")),
        ([1, {}], ("TypeError", "unhashable type: 'dict'")),
    ],
)
def test_declared_hash_body(library, args, expected):
    import just.capi.gen_capi_native_tests as generator

    assert generator.call(__import__(library), "FiniteSet.compare", args, {}) == expected
