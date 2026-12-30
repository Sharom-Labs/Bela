"""Egyptian expansions fail safely before oversized allocations."""

import importlib

import pytest
from pristine_python import run_bela


@pytest.mark.parametrize("algorithm", ["graham_jewett", "takenouchi"])
@pytest.mark.parametrize("x,y", [(1, 5), (2, 3), (3, 7), (5, 6), (0, 5), (-3, 5)])
def test_egyptian_kernel_matches_sympy(algorithm, x, y):
    def run(package):
        module = importlib.import_module(f"{package}.ntheory.egyptian_fraction")
        return getattr(module, f"egypt_{algorithm}")(x, y)

    assert run("sympy_bela") == run("sympy")


@pytest.mark.parametrize("algorithm", ["graham_jewett", "takenouchi"])
@pytest.mark.parametrize(
    "x,y",
    [(10_000_000, 3), (2**100, 3), (100_000, 2**8192)],
    ids=["large-count", "unaddressable-count", "large-denominator"],
)
def test_egyptian_allocation_is_a_python_exception(algorithm, x, y):
    # Do not ask live SymPy to materialize these lists or finish these
    # explosive algorithms. bela deliberately bounds working storage;
    # previously it could abort the whole interpreter (or return [] for
    # counts that did not fit usize).
    code = f"""
import importlib
f = getattr(importlib.import_module('sympy_bela.ntheory.egyptian_fraction'), 'egypt_{algorithm}')
try:
    f({x}, {y})
except MemoryError:
    pass
else:
    raise AssertionError('allocation did not raise MemoryError')
"""
    result = run_bela(code, timeout=10)
    assert result.returncode == 0, result.stderr


@pytest.mark.parametrize("algorithm", ["Graham Jewett", "Takenouchi"])
def test_public_egyptian_fraction_allocation_error(algorithm):
    code = f"""
import sympy_bela.sympy as sympy_bela
try:
    sympy_bela.egyptian_fraction(sympy_bela.Rational(10_000_000, 20_000_001), {algorithm!r})
except MemoryError:
    pass
else:
    raise AssertionError('allocation did not raise MemoryError')
"""
    result = run_bela(code, timeout=10)
    assert result.returncode == 0, result.stderr
