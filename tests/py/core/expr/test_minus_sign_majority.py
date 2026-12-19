"""Minus-sign queries agree with SymPy across signed expression inputs."""

import itertools

import pytest
import sympy
import sympy_bela.sympy as sympy_bela


@pytest.mark.parametrize("size", range(1, 7))
@pytest.mark.parametrize("commutative", [True, False])
def test_minus_sign_majorities(size, commutative):
    def results(library):
        symbols = library.symbols("x:6", commutative=commutative)
        return [
            library.Add(
                *(sign * symbol for sign, symbol in zip(signs, symbols)),
                evaluate=False,
            ).could_extract_minus_sign()
            for signs in itertools.product((-1, 1), repeat=size)
        ]

    assert results(sympy_bela) == results(sympy)
