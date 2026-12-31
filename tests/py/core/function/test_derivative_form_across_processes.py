"""A derivative with a dummy variable is the same in every process: the number of
the dummy comes from the expression only."""

import os
import sys

import pytest
import sympy_bela.sympy as sp
from pristine_python import run_limited

CODE = """
from sympy_bela import to_bytes
from sympy_bela.sympy import Dummy, Function, Matrix, Symbol, besselj, diff
Dummy()  # the numbers of others start anywhere
x, g = Symbol("x"), Function("g")
f = besselj(g(x), x**2 + 1)
for derivative in (diff(f, x, 2), Matrix([f]).jacobian([g(x), x]).diff(x)):
    print(derivative)
    print(to_bytes(derivative).hex())
"""


def test_a_derivative_is_the_same_in_every_process():
    def form(seed):
        env = dict(os.environ, PYTHONHASHSEED=seed)
        command = [sys.executable, "-c", CODE]
        result = run_limited(command, cpu=30, env=env, capture_output=True, text=True)
        assert result.returncode == 0, result.stderr
        return result.stdout

    forms = {form(seed) for seed in ("0", "1", "2", "3")}
    assert len(forms) == 1 and "Derivative" in forms.pop()


x = sp.Symbol("x")
f, g = sp.symbols("f g", cls=sp.Function)
A = x**2 + 1
INNER = g(A).diff(x)  # has a dummy with the number that A gives


@pytest.mark.parametrize("outer", [f(A, INNER), f(INNER, A), f(A, INNER).diff(x)])
def test_nested_derivatives_do_not_capture_a_dummy(outer):
    def known(e):
        e = e.replace(g, sp.sin).replace(f, lambda u, v: u**2 * v + sp.exp(v / 9))
        return e.doit()

    point = {x: sp.Rational(3, 7)}
    # First the derivative and then the functions, and the other way around.
    late = known(outer.diff(x)).subs(point)
    early = known(outer).diff(x).subs(point)
    assert abs(sp.N(late - early)) < 1e-10 * abs(sp.N(early))


def test_a_free_dummy_of_another_derivative_is_not_captured():
    (dummy,) = INNER.atoms(sp.Dummy)
    derivative = f(A, dummy).diff(x)
    assert dummy in derivative.free_symbols
    value = derivative.replace(f, lambda u, v: u**2 * v).doit()
    assert sp.expand(value - 4 * x * A * dummy) == 0


def test_a_product_of_an_unfinished_substitution():
    # Once a symbol named "_p**2" was in the result, where `p**2` belongs.
    p, v, d = sp.Symbol("p"), sp.Symbol("v"), sp.Dummy("d")
    e = 3 * sp.Subs(sp.Derivative(f(d, v), d, v), d, x + 1)
    for point in (p**2, 2 * p):
        assert e.subs(v, point).free_symbols == {p, x}
        assert sp.Subs(e, v, point).doit().free_symbols == {p, x}
