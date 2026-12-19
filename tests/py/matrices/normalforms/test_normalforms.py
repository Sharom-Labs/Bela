"""Matrix normal forms against SymPy."""

import importlib

import sympy
import sympy_bela.sympy as sympy_bela


def test_smith_handles_poly_cells_without_mutating_the_matrix():
    results = []
    for lib in [sympy, sympy_bela]:
        module = importlib.import_module(lib.__name__ + ".matrices.normalforms")
        x = lib.Symbol("x")
        matrix = lib.Matrix([[lib.Poly(x + 1, x), 0], [0, lib.Poly(2 * x + 2, x)]])
        before = list(matrix)
        results.append(
            str(module.smith_normal_form(matrix, domain=lib.QQ.poly_ring(x)))
        )
        assert list(matrix) == before
    assert results[0] == results[1]
