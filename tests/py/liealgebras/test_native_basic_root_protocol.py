"""Basic roots preserve live repetition and indexed assignment protocols."""

import importlib
from types import SimpleNamespace

import pytest


def owner(library, series):
    return getattr(
        importlib.import_module(f"{library}.liealgebras.type_{series.lower()}"),
        "Type" + series,
    )


@pytest.mark.parametrize("series", list("ABCDEF"))
@pytest.mark.parametrize("rank", [-3, 0, 3, 3.0, True])
@pytest.mark.parametrize(
    "index", [0, 1.5, 100, 10**100, slice(None), slice(None, None, 0), slice(1.5, None)]
)
def test_basic_root_mutated_rank_and_index_errors(series, rank, index):
    def outcome(library):
        try:
            return owner(library, series).basic_root(SimpleNamespace(n=rank), index, 0)
        except Exception as error:  # noqa: BLE001 — compare the exception itself
            return type(error).__name__, str(error)

    assert outcome("sympy_bela") == outcome("sympy")
