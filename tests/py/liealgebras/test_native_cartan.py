"""Native Cartan methods preserve live and rank-independent source fields."""

import importlib

import pytest


@pytest.mark.parametrize("letter,rank", [("A", 3), ("F", 4), ("G", 2)])
def test_mutated_rank_matches_source(letter, rank):
    results = []
    for lib in ("sympy", "sympy_bela"):
        module = importlib.import_module(f"{lib}.liealgebras.type_{letter.lower()}")
        obj = getattr(module, f"Type{letter}")(rank)
        obj.n = 5
        results.append((str(obj.cartan_matrix()), obj.dynkin_diagram()))
    assert results[0] == results[1]
