"""An undefined function first met in a parsed string, before any
`Function(name)` in the process, is an application of SymPy's class
`Function(name)` (not a bare engine object). Each case runs in a fresh
interpreter: once `Function("f")` exists, the class is already there."""

import subprocess
import sys

import pytest

CASES = [
    "sympify('f(x)')",
    "sympify('g(x, y) + 1').args[1]",
    "parse_expr('h(x)').func",
    "sympify('f(x)').diff(x)",
]

PROBE = """
from {lib} import *
x = Symbol('x')
v = {src}
print(type(v).__name__, srepr(v), getattr(v, 'func', v) is Function(getattr(v, 'func', v).__name__) if hasattr(getattr(v, 'func', v), '__name__') else '-')
"""


def fresh(lib, src):
    out = subprocess.run(
        [sys.executable, "-c", PROBE.format(lib=lib, src=src)],
        capture_output=True,
        text=True,
        check=False,
    )
    return out.stdout.strip() or out.stderr.strip().splitlines()[-1]


@pytest.mark.parametrize("src", CASES)
def test_first_use_in_a_fresh_process(src):
    assert fresh("sympy_bela.sympy", src) == fresh("sympy", src)
