"""Gosper's algorithm (sympy.concrete.gosper): gosper_normal's normal form
and output domain, its errors, and table-fuzzer gosper_term / gosper_sum /
gosper_normal findings through the catalog runner, against SymPy."""

# Repository paths for directly executed tooling scripts.
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[3]))
sys.path.insert(0, str(Path(__file__).resolve().parents[3] / "just"))

import importlib

import pytest
import sympy
import sympy_bela.sympy as sympy_bela
from _native_case_types import E

from just.capi.gen_capi_native_tests import call


def result(thunk):
    try:
        return ("ok", str(thunk()))
    except Exception as e:  # noqa: BLE001 -- reference exception parity
        return (type(e).__name__, str(e))


@pytest.mark.parametrize(
    "f,g",
    [
        ("4*x+5", "2*(4*x+1)*(2*x+3)"),
        ("x**2+1", "x+1"),
        ("x+sqrt(5)", "x-1"),
        ("1", "1"),
    ],
)
@pytest.mark.parametrize("as_poly", [False, True])
@pytest.mark.parametrize("polys", [False, True])
def test_normal_form(f, g, as_poly, polys):
    def run(lib):
        fn = importlib.import_module(f"{lib.__name__}.concrete.gosper").gosper_normal
        x = lib.Symbol("x")
        a, b = lib.sympify(f), lib.sympify(g)
        if as_poly:
            a, b = lib.Poly(a, x), lib.Poly(b, x)
        return result(lambda: fn(a, b, x, polys=polys))

    assert run(sympy_bela) == run(sympy)


@pytest.mark.parametrize("text", ["sin(x)", "1/x", "[1]", "True"])
def test_invalid_polynomial(text):
    def run(lib):
        fn = importlib.import_module(f"{lib.__name__}.concrete.gosper").gosper_normal
        return result(lambda: fn(lib.sympify(text), 1, lib.Symbol("x")))

    assert run(sympy_bela) == run(sympy)


@pytest.mark.parametrize(
    "op,args",
    [
        # gosper_term's Poly(coeffs, n) has monomials even when n is a number
        # (n**e evaluated to 1 for n = 1).
        ("gosper_term", [E("x"), E("1")]),
        ("gosper_term", [E("x**2"), E("3")]),
        ("gosper_sum", [E("x"), E("(1/6, 1, 1)")]),
        ("gosper_sum", [E("k"), E("(k, 1, n)")]),
        # Over RR, `ground_roots` gives Floats (never `is_Integer`) except
        # the zero root (was NotImplementedError).
        ("gosper_normal", [E("x"), E("1.0*x"), E("x")]),
        ("gosper_normal", [E("1.0*n"), E("n + 2"), E("n")]),
        ("gosper_normal", [E("0.5*n*(n + 1)"), E("(n + 3)*(n + 2)"), E("n")]),
    ],
)
def test_catalog_findings(op, args):
    assert call(sympy_bela, op, args, {}) == call(sympy, op, args, {})
