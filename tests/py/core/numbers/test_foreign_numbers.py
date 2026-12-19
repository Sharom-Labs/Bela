"""Arithmetic and comparisons between expressions and other packages'
numbers (mpmath, numpy, fractions, decimal) and numpy arrays, against
SymPy: operands are converted with ``_sympify``, the number classes join
Python's numeric tower and arrays leave foreign operands to them."""

import decimal
import fractions
import numbers

import mpmath
import pytest
import sympy
import sympy_bela.sympy as sympy_bela
from relational_display import assert_relational_display

numpy = pytest.importorskip("numpy")

OTHERS = {
    "mpf": lambda: mpmath.mpf(1),
    "mpc": lambda: mpmath.mpc(1, 2),
    "np.int64": lambda: numpy.int64(2),
    "np.float32": lambda: numpy.float32(0.5),
    "Fraction": lambda: fractions.Fraction(1, 3),
    "Decimal": lambda: decimal.Decimal("0.5"),
    "ndarray": lambda: numpy.array([1.0, 0.0]),
}

LHS = {
    "x": lambda M: M.Symbol("x"),
    "Integer": lambda M: M.Integer(2),
    "Rational": lambda M: M.Rational(1, 2),
    "Float": lambda M: M.Float(2),
    "pi": lambda M: M.pi,
    "sin(1)": lambda M: M.sin(1),
    "array": lambda M: M.ImmutableDenseNDimArray([1, 0]),
}

OPS = ["+", "-", "*", "/", "**", "<", "=="]


def run(M, lhs, other, op, reflected):
    left, right = LHS[lhs](M), OTHERS[other]()
    if reflected:
        left, right = right, left
    try:
        r = eval(f"a {op} b", {"a": left, "b": right})
        return f"{type(r).__name__}: {r}".replace("\n", " ")
    except Exception as e:  # noqa: BLE001
        return f"ERR {type(e).__name__}"


@pytest.mark.parametrize("reflected", [False, True])
@pytest.mark.parametrize("op", OPS)
@pytest.mark.parametrize("other", sorted(OTHERS))
@pytest.mark.parametrize("lhs", sorted(LHS))
def test_operators_as_sympy(lhs, other, op, reflected):
    if (lhs, other, op, reflected) == ("Float", "Fraction", "==", False):
        # SymPy raises AttributeError (Fraction.__eq__ asks a Float for .imag)
        assert run(sympy_bela, lhs, other, op, reflected) == "bool: False"
        return
    got = run(sympy_bela, lhs, other, op, reflected)
    assert_relational_display(got, run(sympy, lhs, other, op, reflected))


@pytest.mark.parametrize(
    "abc, cls",
    [
        (numbers.Number, "Number"),
        (numbers.Real, "Float"),
        (numbers.Rational, "Rational"),
        (numbers.Integral, "Integer"),
    ],
)
def test_numeric_tower(abc, cls):
    assert issubclass(getattr(sympy_bela, cls), abc)


@pytest.mark.parametrize("src", ["Integer(7)", "Rational(-3, 4)"])
def test_numerator_denominator_are_ints(src):
    a, b = eval(src, vars(sympy_bela)), eval(src, vars(sympy))
    assert (a.numerator, a.denominator) == (b.numerator, b.denominator)
    assert type(a.numerator) is type(b.numerator) is int
