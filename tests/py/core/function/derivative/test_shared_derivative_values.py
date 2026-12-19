"""Derivatives of expressions with shared parts have the right value.

One differentiation remembers the derivative of each distinct node, so a
part reached along many paths is differentiated once. The remembered
answers must be the ones a fresh differentiation gives: on random shared
expressions, the derivative agrees with a central finite difference, and (for an undefined function)
with differentiating after the function is made concrete.
"""

import mpmath
from hypothesis import given
from hypothesis import strategies as st
from sympy_bela import sympy as sp

x, y, t = sp.symbols("x y t")
F = sp.Function("F")
# What F stands for when the derivative is evaluated.
CONCRETE = sp.Lambda(t, sp.sin(t) + t**2 / 3)
POINT = {x: sp.Rational(3, 7), y: sp.Rational(-5, 11)}
STEP = "1e-12"

UNARY = {
    "sin": sp.sin,
    "cos": sp.cos,
    "square": lambda a: a**2,
    "F": F,
}
BINARY = {"add": lambda a, b: a + b, "mul": lambda a, b: a * b}


@st.composite
def shared_expressions(draw):
    """A random DAG over x and y: each step combines earlier nodes, the
    most recent ones most often, so later nodes reuse earlier ones."""
    nodes = [x, y, x + y]
    for _ in range(draw(st.integers(2, 7))):
        pick = lambda: nodes[-1 - draw(st.integers(0, min(3, len(nodes) - 1)))]
        if draw(st.booleans()):
            op = UNARY[draw(st.sampled_from(sorted(UNARY)))]
            nodes.append(nodes[-1] + op(pick()))
        else:
            op = BINARY[draw(st.sampled_from(sorted(BINARY)))]
            nodes.append(op(pick(), pick()))
    return nodes[-1]


def concrete(e):
    return e.replace(F, CONCRETE).doit()


def value(e, dx=0):
    point = {x: POINT[x] + dx, y: POINT[y]}
    with mpmath.workdps(40):
        return mpmath.mpf(str(sp.N(e.subs(point), 40)))


def finite_difference(e):
    step = sp.Float(STEP, 40)
    with mpmath.workdps(40):
        return (value(e, step) - value(e, -step)) / (2 * mpmath.mpf(STEP))


def close(a, b):
    return abs(a - b) <= 1e-8 * max(1, abs(b))


@given(shared_expressions())
def test_derivative_of_a_shared_expression_has_its_value(e):
    plain = concrete(e)
    expected = finite_difference(plain)
    assert close(value(concrete(e.diff(x))), expected)
    assert close(value(plain.diff(x)), expected)
