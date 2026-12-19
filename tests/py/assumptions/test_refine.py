"""`refine` against SymPy: power branches, matrix refinement and helpers."""

import importlib

import pytest
import sympy as sp
import sympy_bela.sympy as s
import sympy_bela.sympy as sr


@pytest.mark.parametrize("exponent", [2, 6, 10])
def test_principal_sqrt_of_imaginary_power(exponent):
    x = s.Symbol("x")
    expr = s.sqrt(x**exponent)
    got = s.refine(expr, s.Q.imaginary(x))
    for sample in (s.I, -s.I, 2 * s.I, -2 * s.I):
        assert got.subs(x, sample) == expr.subs(x, sample)
    assert s.refine(expr, s.Q.real(x)) == s.Abs(x) ** (exponent // 2)


def test_odd_inner_power_over_negative_reals():
    x = s.Symbol("x")
    expr = s.sqrt(x**3)
    got = s.refine(expr, s.Q.negative(x))
    assert got.subs(x, -4) == 8 * s.I


def outcome(call):
    try:
        return ("ok", str(call()))
    except Exception as e:  # noqa: BLE001 -- reference exception parity
        return (type(e).__name__, str(e))


@pytest.mark.parametrize("i,j", [(0, 1), (1, 0), (1, 1)])
@pytest.mark.parametrize("assumption", ["symmetric", "not_symmetric", "true"])
def test_matrix_refinement(i, j, assumption):
    def run(lib):
        fn = importlib.import_module(
            f"{lib.__name__}.assumptions.refine"
        ).refine_matrixelement
        m = lib.MatrixSymbol("X", 3, 3)
        a = {
            "symmetric": lib.Q.symmetric(m),
            "not_symmetric": ~lib.Q.symmetric(m),
            "true": True,
        }[assumption]
        return outcome(lambda: fn(m[i, j], a))

    assert run(sr) == run(sp)


@pytest.mark.parametrize("text", ["x", "x+y", "x+y+z", "x+y+z+t"])
def test_unpack(text):
    def run(lib):
        fn = importlib.import_module(
            f"{lib.__name__}.assumptions.refine"
        ).refine_matrixelement
        return outcome(lambda: fn(lib.sympify(text), True))

    assert run(sr) == run(sp)


def test_refine_helper_is_not_recursive():
    for lib in (sr, sp):
        mod = importlib.import_module(f"{lib.__name__}.assumptions.refine")
        x, y = lib.symbols("x y")
        assert mod.refine_abs(lib.Abs(x + lib.Abs(y)), lib.Q.negative(y)) is None
