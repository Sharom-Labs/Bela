"""A derivative with a dummy variable prints the same in every process."""

import os
import sys

from pristine_python import run_limited

CODE = """
from sympy_bela.sympy import Function, Symbol, besselj, diff
x, g = Symbol("x"), Function("g")
print(diff(besselj(g(x), x**2 + 1), x, 2))
"""


def test_a_derivative_prints_the_same_in_every_process():
    def form(seed):
        env = dict(os.environ, PYTHONHASHSEED=seed)
        command = [sys.executable, "-c", CODE]
        return run_limited(command, cpu=30, env=env, capture_output=True, text=True).stdout

    forms = {form(seed) for seed in ("0", "1", "2", "3", "random")}
    assert len(forms) == 1 and "Derivative" in forms.pop()
