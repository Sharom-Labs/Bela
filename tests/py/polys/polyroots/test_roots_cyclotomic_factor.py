"""``roots_cyclotomic(f, factor=True)`` against SymPy's."""

import importlib

import pytest
from compat_imports import import_compat


def run(name, n):
    M = import_compat(name)
    pr = importlib.import_module(name + ".polys.polyroots")
    x = M.Symbol("x")
    f = M.cyclotomic_poly(n, x, polys=True)
    return [str(r) for r in pr.roots_cyclotomic(f, factor=True)]


@pytest.mark.parametrize("n", [1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 12])
def test_same_as_sympy(n):
    assert run("sympy_bela", n) == run("sympy", n)
