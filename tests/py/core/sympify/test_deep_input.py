"""Deep or self-containing input raises an exception; it never ends the process."""

import subprocess
import sys

import pytest

SETUP = """
import sys
from sympy_bela.sympy import *
x = Symbol("x")
def deep(f, n, e=x):
    for _ in range(n):
        e = f(e)
    return e
def nest(kind, n):
    value = kind([1])
    for _ in range(n):
        value = kind([value])
    return value
loop = []; loop.append(loop)
twice = []; twice.extend([twice, twice])
table = {}; table[1] = table
"""
CASES = [
    "sympify(loop)",
    "Tuple(loop)",
    "Matrix(loop)",
    "sympify(twice)",
    "simplify(twice)",
    "sympify(table)",
    "sympify(nest(list, 10000))",
    "sympify(nest(tuple, 200000))",
    "sympify({1: nest(list, 100000)})",
    "sympify('(' * 3000 + 'x' + ')' * 3000)",
    "sympify('-' * 30000 + 'x')",
    "sympify('sin(' * 50000 + 'x' + ')' * 50000)",
    "sympify('x' + '**x' * 100000)",
    "sympify('~' * 30000 + 'x')",
    "together(deep(lambda e: 1/(e + 1), 100000))",
    "factor(deep(lambda e: sqrt(e + 1), 20000))",
    "Matrix([[deep(lambda e: sqrt(e + 1), 20000), 1], [1, 1]]).det()",
    "deep(lambda e: sin(e) + 1, 100000).compare(deep(lambda e: sin(e) + 1, 100000, Symbol('y')))",
    "lambdify(x, deep(lambda e: sin(e) + 1, 100000))",
    "latex(deep(lambda e: sin(e) + 1, 20000))",
    "srepr(deep(lambda e: sin(e) + 1, 20000))",
    "deep(lambda e: sin(e) + 1, 20000).series(x, 0, 2)",
    "default_sort_key(deep(lambda e: sin(e) + 1, 5000))",
]


@pytest.mark.parametrize("case", CASES)
def test_deep_input(case):
    code = f"{SETUP}\ntry:\n    {case}\nexcept Exception as error:\n    print(type(error).__name__)\nassert sin(x).diff(x) == cos(x)\n"
    done = subprocess.run([sys.executable, "-c", code], capture_output=True, text=True, timeout=60)
    assert done.returncode == 0, done.stderr[-500:]


SHAPES = {
    "roots": "deep(lambda e: sqrt(e + 1), 20000)",
    "fractions": "deep(lambda e: 1/(e + 1), 20000)",
    "exponentials": "deep(lambda e: exp(e)*x, 20000)",
    "undefined": "deep(lambda e: Function('f')(e, x), 20000)",
}
FUNCTIONS = [
    "cancel(E)",
    "trigsimp(E)",
    "powsimp(E)",
    "collect(E, x)",
    "E.rewrite(exp)",
    "unpolarify(E)",
    "E.equals(E + 1)",
    "E.is_real",
    "ask(Q.real(E))",
    "str(E)",
]


@pytest.mark.parametrize("shape", SHAPES)
def test_functions_of_deep_expressions(shape):
    # One process for all of them: the last name is the one that ended it.
    steps = "".join(
        f"print({function!r}, flush=True)\ntry:\n    {function}\nexcept Exception:\n    pass\n"
        for function in FUNCTIONS
    )
    code = f"{SETUP}\nE = {SHAPES[shape]}\n{steps}"
    done = subprocess.run([sys.executable, "-c", code], capture_output=True, text=True, timeout=60)
    assert done.returncode == 0, done.stdout.splitlines()[-1]


def test_ordinary_nesting():
    from sympy_bela.sympy import Symbol, sympify

    x = Symbol("x")
    assert sympify("(" * 150 + "x" + ")" * 150) == x
    assert sympify("-" * 200 + "x") == x
    value = 1
    for _ in range(50):
        value = [value]
    result = sympify(value)
    for _ in range(50):
        (result,) = result
    assert result == 1
