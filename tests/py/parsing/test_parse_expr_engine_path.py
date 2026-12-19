"""`parse_expr(s)` with the default arguments goes to the engine's parser
when it can; it must build exactly what Python's parser builds."""

import random

import pytest

from sympy_bela.parsing.sympy_parser import parse_expr, standard_transformations
from sympy_bela.sympy import srepr

ATOMS = ["x", "y", "z1", "alpha", "2", "17", "0.5", "1.25e-3", "3j", "pi", "E", "I", "oo"]
FUNCTIONS = ["sin", "cos", "exp", "log", "sqrt", "Abs", "f", "gamma"]
BINARY = [" + ", " - ", "*", "/", "**", "//", "%", " < ", " >= "]


def expressions(seed, count):
    rng = random.Random(seed)

    def build(depth):
        roll = rng.random()
        if depth == 0 or roll < 0.3:
            return rng.choice(ATOMS)
        if roll < 0.5:
            return f"{rng.choice(FUNCTIONS)}({build(depth - 1)})"
        if roll < 0.6:
            return f"-{build(depth - 1)}"
        if roll < 0.65:
            return f"{build(depth - 1)}!"
        return f"({build(depth - 1)}{rng.choice(BINARY)}{build(depth - 1)})"

    return [build(3) for _ in range(count)]


def python_parser(s):
    # A transformations tuple equal to the default but not it: Python's path.
    return parse_expr(s, transformations=tuple(standard_transformations))


def outcome(parse, s):
    try:
        e = parse(s)
    except Exception as error:  # noqa: BLE001 - the same error is the contract
        return ("raises", type(error).__name__)
    return (type(e).__name__, srepr(e), str(e))


@pytest.mark.parametrize("seed", range(4))
def test_the_engine_path_builds_what_python_builds(seed):
    cases = expressions(seed, 60) + [
        "x^2",
        "x ^ y",
        "  x + 1  ",
        "x +\n 1",
        "(1, 2)",
        "True",
        "Mod(x, 0)",
        "N",
        "1.0000000000000000001",
        "x!!",
        "Q",
        "lambda x: x",
        "Matrix([1, 2])",
    ]
    for s in cases:
        assert outcome(parse_expr, s) == outcome(python_parser, s), s

