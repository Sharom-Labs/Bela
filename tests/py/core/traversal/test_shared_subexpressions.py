"""Expressions whose written-out tree has more than 2**60 nodes, from a few
hundred distinct ones: every operation here visits each distinct one once."""

import math

import pytest
from sympy_bela.sympy import (
    Matrix, Symbol, cos, count_ops, cse, exp, lambdify, sin, symbols)
from sympy_bela.sympy.utilities.lambdify import implemented_function

x, y = symbols("x y")
LEVELS = 60


def shared(step, levels=LEVELS, start=x):
    e = start
    for _ in range(levels):
        e = step(e)
    return e


def small(e):
    return sin(e) * cos(e) + y


DEEP = shared(small)


def value(a, b):
    for _ in range(LEVELS):
        a = math.sin(a) * math.cos(a) + b
    return a


@pytest.mark.parametrize("modules", ["math", "mpmath"])
def test_lambdify(modules):
    f = lambdify((x, y), DEEP, modules, cse=True)
    assert float(f(0.3, 0.2)) == pytest.approx(value(0.3, 0.2), rel=1e-12)
    g = lambdify((x, y), Matrix([[DEEP, x], [DEEP + x, 1]]), "mpmath", cse=True)
    assert float(g(0.3, 0.2)[1, 0]) == pytest.approx(value(0.3, 0.2) + 0.3, rel=1e-12)


def test_lambdify_with_implemented_functions():
    f = implemented_function("f", lambda a: math.sin(a) + 0.25)
    e = shared(lambda e: f(e) * cos(e))
    a = 0.3
    for _ in range(LEVELS):
        a = (math.sin(a) + 0.25) * math.cos(a)
    assert lambdify(x, e, "math", cse=True)(0.3) == pytest.approx(a, rel=1e-12)
    # Two implementations under one name are still refused.
    other = implemented_function("f", lambda a: a + 2)
    for conflict in (e + other(x), [f(x), other(x)], other(e), f(x) + other(x)):
        with pytest.raises(ValueError, match="more than one implementation"):
            lambdify(x, conflict, "math", cse=True)


def test_counts_are_those_of_the_written_out_tree():
    # n sines at one level are 2*n + 1 at the next: 2**k - 1 of each.
    assert DEEP.count(sin) == DEEP.count(cos) == 2**LEVELS - 1
    assert DEEP.count(x) == 2**LEVELS
    assert DEEP.count_ops() == count_ops([DEEP]) == 4 * (2**LEVELS - 1)
    assert count_ops(DEEP, visual=True).coeff(Symbol("SIN")) == 2**LEVELS - 1
    assert shared(small, 100).count_ops() == 4 * (2**100 - 1)
    assert DEEP.find(sin, group=True)[sin(x)] == 2 ** (LEVELS - 1)
    assert len(DEEP.find(sin)) == LEVELS
    # On an expression that can be written out, by its definition.
    e = shared(small, 6)
    nodes = [e]
    for n in nodes:
        nodes.extend(n.args)
    assert e.find(lambda n: n.is_Mul, group=True) == {
        n: nodes.count(n) for n in nodes if n.is_Mul}


def test_rewrite():
    rewritten = DEEP.rewrite(exp)
    assert not rewritten.has(sin, cos)
    f = lambdify((x, y), rewritten, "mpmath", cse=True)
    assert complex(f(0.3, 0.2)) == pytest.approx(value(0.3, 0.2), rel=1e-12)


def test_cse_with_ignored_symbols():
    replacements, (reduced,) = cse(DEEP, ignore=[y])
    assert all(not e.has(y) for _, e in replacements)
    for s, e in reversed(replacements):
        reduced = reduced.xreplace({s: e})
    assert reduced == DEEP


def test_evalf_with_substitution():
    e = shared(lambda e: sin(e) * exp(-e) + x)
    a = 0.1
    for _ in range(LEVELS):
        a = math.sin(a) * math.exp(-a) + 0.1
    assert float(e.evalf(subs={x: 0.1})) == pytest.approx(a, rel=1e-12)
