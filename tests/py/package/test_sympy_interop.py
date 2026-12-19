"""bela against SymPy on random expressions built the same way in both."""

import random

import pytest
import sympy
import sympy_bela.sympy as s
from sympy_interop import close, evaluate, numeric, random_program
from sympy_bela._interop import from_sympy_package, to_sympy_package

N_CASES = 300


def cases():
    rng = random.Random(28095)
    return [random_program(rng, 4) for _ in range(N_CASES)]


@pytest.mark.parametrize("prog", cases())
def test_roundtrip_and_numeric_agreement(prog):
    ours = evaluate(prog, s)
    theirs = evaluate(prog, sympy)
    # Structure survives a round trip through SymPy.
    package_expr = to_sympy_package(ours)
    assert isinstance(package_expr, sympy.Basic)
    restored = from_sympy_package(package_expr)
    assert isinstance(restored, s.Basic)
    assert restored == ours
    # Both libraries agree on whether a division by zero happened...
    ours_special = ours.has(s.zoo, s.nan)
    assert ours_special == theirs.has(sympy.zoo, sympy.nan)
    # ...and otherwise agree numerically.
    if not ours_special:
        assert close(numeric(package_expr), numeric(theirs))
