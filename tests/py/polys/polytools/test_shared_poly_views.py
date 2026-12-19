"""Poly view identity and strict-vs-pure equality semantics."""

import pytest
import sympy
import sympy_bela.sympy as sympy_bela


def test_empty_as_poly_returns_an_equal_poly():
    x = sympy_bela.Symbol("x")
    p = sympy_bela.Poly(x + 1, x)
    assert p.as_poly() == p


@pytest.mark.parametrize("strict", [False, True])
@pytest.mark.parametrize(
    "left_pure,right_pure", [(False, False), (False, True), (True, False), (True, True)]
)
def test_poly_and_pure_poly_equality(strict, left_pure, right_pure):
    outcomes = []
    for lib in [sympy_bela, sympy]:
        x, y = lib.symbols("x y")
        left = (lib.PurePoly if left_pure else lib.Poly)(x + 1, x)
        right = (lib.PurePoly if right_pure else lib.Poly)(y + 1, y)
        outcomes.append((left.eq(right, strict=strict), left.ne(right, strict=strict)))
    assert outcomes[0] == outcomes[1]
    assert outcomes[0][0] is not outcomes[0][1]
