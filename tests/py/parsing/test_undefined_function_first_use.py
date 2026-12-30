"""An undefined function first met in a parsed string, before any
`Function(name)` in the process, is an application of SymPy's class
`Function(name)` (not a bare engine object). Each case runs in a fresh
process: once `Function("f")` exists, the class is already there."""

import pytest
from pristine_python import PristinePython, run_bela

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


@pytest.fixture(scope="module")
def run_sympy():
    runner = PristinePython()
    yield runner.run
    runner.close()


def fresh(run, lib, src):
    # Each child is forked from a process that has only imported the library.
    out = run(PROBE.format(lib=lib, src=src))
    return out.stdout.strip() or out.stderr.strip().splitlines()[-1]


@pytest.mark.parametrize("src", CASES)
def test_first_use_in_a_fresh_process(src, run_sympy):
    ours = fresh(run_bela, "sympy_bela.sympy", src)
    assert ours == fresh(run_sympy, "sympy", src)
