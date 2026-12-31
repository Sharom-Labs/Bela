"""A derivative with a dummy variable prints the same in every process."""

from pristine_python import run_bela

CODE = """
from sympy_bela.sympy import Function, Symbol, besselj, diff
x, g = Symbol("x"), Function("g")
print(diff(besselj(g(x), x**2 + 1), x, 2))
"""


def test_a_derivative_prints_the_same_in_every_process():
    forms = {run_bela(CODE).stdout for _ in range(4)}
    assert len(forms) == 1 and "Derivative" in forms.pop()
