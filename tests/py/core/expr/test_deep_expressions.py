"""Deeply nested expressions: facts are found or unknown, and printing,
substitution, and differentiation go at least as deep as in SymPy."""

import pytest

from sympy_bela.sympy import Function, Symbol, exp, latex, sin, srepr

x = Symbol("x")
r = Symbol("r", real=True)
f = Function("f")
FACTS = ["real", "zero", "positive", "commutative", "finite", "integer", "complex", "imaginary", "negative"]
STEPS = {
    "exp": lambda e: exp(e, evaluate=False),
    "sin": lambda e: sin(e) + 1,
    "fraction": lambda e: 1 / (e + x),
    "function": lambda e: f(e, 2),
}


def nested(step, depth, start=x):
    for _ in range(depth):
        start = STEPS[step](start)
    return start


@pytest.mark.parametrize("step", STEPS)
@pytest.mark.parametrize("fact", FACTS)
def test_facts_never_raise(step, fact):
    shallow = getattr(nested(step, 5), f"is_{fact}")
    assert getattr(nested(step, 3000), f"is_{fact}") == shallow


@pytest.mark.parametrize("depth", [2, 900, 20000])
def test_facts_reach_the_top(depth):
    e = nested("exp", depth, r)
    assert e.is_real is True and e.is_positive is True and e.is_zero is False


@pytest.mark.parametrize("step", STEPS)
def test_printing(step):
    e = nested(step, 900)
    for printer in (str, repr, srepr, latex):
        assert len(printer(e)) > 900


@pytest.mark.parametrize("step", ["exp", "fraction", "function"])
def test_substitution_and_derivative(step):
    y = Symbol("y")
    e = nested(step, 900)
    assert e.subs(x, y) == e.xreplace({x: y})
    assert nested(step, 150).diff(x) != 0


def test_conjugate():
    for step in ("exp", "sin", "fraction"):
        e = nested(step, 100)
        assert e.conjugate() == e.xreplace({x: x.conjugate()})
