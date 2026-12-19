"""Sparse coefficient domains retain huge powers, including coupled entries."""

import pytest
import sympy
import sympy_bela.sympy as sympy_bela


@pytest.mark.parametrize("exponent", [2**40 + 1, 2**64 + 1])
@pytest.mark.parametrize("permutation", [(0, 1, 2), (2, 0, 1), (1, 2, 0)])
@pytest.mark.parametrize("coupling", ["power", "unused", "complex_field"])
def test_off_block_large_power_preserves_original_domain(
    exponent, permutation, coupling
):
    def run(M):
        x, y, n, t = M.symbols("x y n t")
        entry = x**exponent
        if coupling == "unused":
            entry = y**exponent
        elif coupling == "complex_field":
            entry = M.Float("0.125", 60) * M.I * y**exponent / M.log(n)
        matrix = M.Matrix([[0, 0, entry], [0, 0, 1], [0, x, 0]])
        matrix = matrix.extract(permutation, permutation)
        polynomial = matrix.charpoly(t)
        return (
            M.srepr(polynomial.as_expr()),
            str(polynomial.domain),
            tuple(M.srepr(c) for c in polynomial.all_coeffs()),
        )

    assert run(sympy_bela) == run(sympy)


@pytest.mark.parametrize("exponent", [17, 2**64 + 1, 2**128 + 1])
@pytest.mark.parametrize("permutation", [(0, 1, 2), (2, 0, 1)])
@pytest.mark.parametrize("ground", ["integer", "rational", "real", "complex", "field"])
def test_coupled_large_coefficient_powers(exponent, permutation, ground):
    def run(M):
        x, t = M.symbols("x t")
        coefficient = {
            "integer": M.Integer(1),
            "rational": M.Rational(2, 3),
            "real": M.Float("0.125", 60),
            "complex": M.Float("0.125", 60) * M.I,
            "field": M.Float("0.125", 60) * M.I / M.pi,
        }[ground]
        matrix = M.Matrix([[0, 1, coefficient * x**exponent], [1, 0, 1], [1, x, 0]])
        polynomial = matrix.extract(permutation, permutation).charpoly(t)
        return (
            M.srepr(polynomial.as_expr()),
            str(polynomial.domain),
            tuple(M.srepr(c) for c in polynomial.all_coeffs()),
        )

    assert run(sympy_bela) == run(sympy)


def test_original_coupled_complex_fraction_field_finding():
    def run(M):
        x, t = M.symbols("x t")
        r = M.Symbol("r", real=True)
        o = M.Symbol("o", odd=True)
        n = M.Symbol("n", negative=True)
        matrix = M.Matrix(
            [
                [M.Float("1.0") * r, M.log(n, -1), x ** (2**64 + 1)],
                [5, o, 1],
                [5, M.I * x, 3],
            ]
        )
        polynomial = matrix.charpoly(t)
        return (
            M.srepr(polynomial.as_expr()),
            str(polynomial.domain),
            tuple(M.srepr(c) for c in polynomial.all_coeffs()),
        )

    assert run(sympy_bela) == run(sympy)
