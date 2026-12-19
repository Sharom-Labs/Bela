"""Cartan parity uses the declared operation even with a different receiver."""

# Repository paths for directly executed tooling scripts.
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[2]))
sys.path.insert(0, str(Path(__file__).resolve().parents[2] / "just"))


import importlib

import pytest


@pytest.mark.parametrize("library", ["sympy", "sympy_bela"])
@pytest.mark.parametrize(
    "operation,args,expected",
    [
        (
            "TypeA.highest_root",
            [None],
            ("AttributeError", "'NoneType' object has no attribute 'basic_root'"),
        ),
        ("TypeF.simple_root", [None, 3], "[0, 0, 0, 1]"),
    ],
)
def test_cartan_unbound_cases(library, operation, args, expected):
    sys.path.insert(0, str(Path(__file__).resolve().parents[2] / "just"))
    import just.capi.gen_capi_native_tests as generator

    assert generator.call(__import__(library), operation, args, {}) == expected


@pytest.mark.parametrize("library", ["sympy", "sympy_bela"])
def test_cartan_declaring_series_cases(library):
    sys.path.insert(0, str(Path(__file__).resolve().parents[2] / "just"))
    import just.capi.gen_capi_native_tests as generator

    module = importlib.import_module(f"{library}.liealgebras.type_a")
    assert (
        generator.call(
            __import__(library), "TypeB.simple_root", [module.TypeA(3), 3], {}
        )
        == "[0, 0, 1]"
    )
