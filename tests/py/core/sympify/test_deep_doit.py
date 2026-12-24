"""Methods that call each other through Python on a deep expression."""

import subprocess
import sys

import pytest

SETUP = """
import signal
from sympy_bela.sympy import *
x = Symbol("x")
def deep(f, n, e=x):
    for _ in range(n):
        e = f(e)
    return e
E = deep(lambda e: sin(e) + 1, DEPTH)
P = deep(lambda e: (e + 1)**x, DEPTH)
"""


def run(code, depth):
    code = SETUP.replace("DEPTH", str(depth)) + code
    done = subprocess.run([sys.executable, "-c", code], check=False, capture_output=True, text=True, timeout=60)
    assert done.returncode == 0, done.stdout[-300:] + done.stderr[-500:]


CASES = [
    "E.doit()",
    "Eq(E, 1).doit()",
    "P.doit()",
    "Sum(E, (x, 1, 3)).doit()",
    "lambdify(x, E)",
    "rust_code(E)",
    "apart(E)",
    "resultant(E, x + 1)",
]


@pytest.mark.parametrize("depth", [700, 30000])
def test_no_crash(depth):
    steps = "".join(
        f"print({case!r}, flush=True)\ntry:\n    {case}\nexcept Exception:\n    pass\n"
        for case in CASES
    )
    run(steps, depth)


def test_time():
    # Each of these took exponential time once an error was waiting.
    steps = "".join(
        f"""
print({case!r}, flush=True)
try:
    {case}
except RecursionError:
    pass
except PolynomialError:
    pass
"""
        for case in ["Poly(E)", "degree(E)", "apart(E)", "factor(E)", "resultant(E, x + 1)"]
    )
    run(steps, 800)
