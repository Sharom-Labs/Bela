"""Noncommutative GE inverses, including the genuine simplify-module export."""

import importlib
from fractions import Fraction

import pytest
import sympy_bela.sympy as s


def test_factor_nc_is_the_existing_native_function_at_the_114_import_path():
    module = importlib.import_module("sympy_bela.sympy.simplify.simplify")
    a, b = s.symbols("a b", commutative=False)
    assert module.factor_nc(a * b + a) == a * (1 + b)


def identity(n):
    return tuple(tuple(Fraction(i == j) for j in range(n)) for i in range(n))


def multiply(a, b):
    return tuple(
        tuple(sum(x * y for x, y in zip(row, col)) for col in zip(*b)) for row in a
    )


def inverse(a):
    """Independent exact Gaussian elimination on plain Fraction values."""
    n = len(a)
    rows = [list(row) + list(unit) for row, unit in zip(a, identity(n))]
    for col in range(n):
        pivot = next(i for i in range(col, n) if rows[i][col])
        rows[col], rows[pivot] = rows[pivot], rows[col]
        value = rows[col][col]
        rows[col] = [x / value for x in rows[col]]
        for i in range(n):
            if i != col:
                value = rows[i][col]
                rows[i] = [x - value * y for x, y in zip(rows[i], rows[col])]
    return tuple(tuple(row[n:]) for row in rows)


def evaluate(expression, values):
    if expression in values:
        return values[expression]
    if expression.is_Rational:
        p, q = expression.as_numer_denom()
        value = Fraction(int(p), int(q))
        return tuple(tuple(value * x for x in row) for row in identity(2))
    if expression.is_Add:
        terms = [evaluate(arg, values) for arg in expression.args]
        return tuple(
            tuple(sum(t[i][j] for t in terms) for j in range(2)) for i in range(2)
        )
    if expression.is_Mul:
        result = identity(2)
        for arg in expression.args:
            result = multiply(result, evaluate(arg, values))
        return result
    if expression.is_Pow:
        base, exponent = expression.args
        assert exponent.is_Integer
        base = evaluate(base, values)
        count = int(exponent)
        if count < 0:
            base, count = inverse(base), -count
        result = identity(2)
        for _ in range(count):
            result = multiply(result, base)
        return result
    raise AssertionError(f"Unexpected inverse entry: {expression!r}")


def assemble(blocks):
    return tuple(
        tuple(value for block in row for value in block[i])
        for row in blocks
        for i in range(2)
    )


@pytest.mark.parametrize("seed", range(1, 7))
def test_noncommutative_inverse_has_both_exact_block_identities(seed):
    a, b, c, d = s.symbols("a b c d", commutative=False)
    symbolic = s.Matrix([[a, b], [c, d]])
    values = {
        a: ((Fraction(seed + 1), Fraction(1)), (Fraction(0), Fraction(1))),
        b: ((Fraction(0), Fraction(1)), (Fraction(1), Fraction(seed))),
        c: ((Fraction(1), Fraction(seed)), (Fraction(0), Fraction(1))),
        d: ((Fraction(seed + 3), Fraction(0)), (Fraction(1), Fraction(seed + 2))),
    }
    assert multiply(values[a], values[b]) != multiply(values[b], values[a])
    original = assemble([[values[a], values[b]], [values[c], values[d]]])
    expected = inverse(original)
    for method in (symbolic.inverse_GE, symbolic.inverse_BLOCK):
        result = method()
        blocks = [[evaluate(result[i, j], values) for j in range(2)] for i in range(2)]
        actual = assemble(blocks)
        assert actual == expected
        assert multiply(actual, original) == identity(4)
        assert multiply(original, actual) == identity(4)
