"""A closed form is given only where it is defined, or the sum stays."""

import pytest

from sympy_bela.sympy import I, N, Rational, S, Sum, Symbol, exp, exp_polar, factorial, log, nan, oo, pi, symbols, zoo
from sympy_bela.sympy.core.relational import Relational

x, y = symbols("x y")
k = Symbol("k", integer=True)
CONVERGENT_AT_ONE = [
    x**k / ((k + 1) * (k + 2)),
    x**k / (k + 1) ** 2,
    x**k / factorial(k + 2),
    x**k / factorial(2 * k + 1),
    (-1) ** k * x ** (2 * k) / (2 * k + 1),
]
DIVERGENT_AT_ONE = [x**k / (2 * k + 1), x**k / (k + 1), (x * y) ** k / (k + 1)]


def partial_sum(term, at):
    """The mean of the last two partial sums."""
    total = last = 0.0
    for j in range(40 if term.has(factorial) else 3000 if abs(at) == 1 else 60):
        last = float(term.subs(k, j).subs(x, at))
        total += last
    return total - last / 2


@pytest.mark.parametrize("term", CONVERGENT_AT_ONE + DIVERGENT_AT_ONE, ids=str)
def test_every_argument_in_the_circle(term):
    total = Sum(term, (k, 0, oo)).doit().subs(y, 1)
    term = term.subs(y, 1)
    # The first term is the whole sum.
    assert not total.subs(x, 0).has(nan, zoo)
    assert total.subs(x, 0).doit() == term.subs(k, 0)
    points = [Rational(1, 2), Rational(-1, 3), S(-1)]
    for at in points + [S(1)] * (term in CONVERGENT_AT_ONE):
        value = total.subs(x, at)
        assert not value.has(nan, zoo)
        assert abs(complex(value.doit().evalf()) - partial_sum(term, at)) < 1e-3


def test_no_condition_without_a_gap():
    total = Sum(x**k / k, (k, 1, oo)).doit()
    assert total.subs(x, 0) == 0
    assert total.args[0].expr == -log(1 - x)


def test_a_gap_that_cancels():
    total = Sum(x**k / factorial(k), (k, 1, oo)).doit()
    assert total.subs(x, 0) == 0 and total.subs(x, 1).is_finite
    # The sum itself is not defined at 0.
    total = Sum(x**k, (k, -1, oo)).doit()
    assert total.subs(x, Rational(1, 2)) == 4


def test_a_gap_outside_the_condition_is_none():
    # 1/(1 - x) has a pole at 1, where the condition is false already.
    n = Symbol("n", integer=True)
    total = Sum(x**n, (n, 0, oo)).doit()
    assert total.args[0].cond == (abs(x) < 1)
    assert total.subs(x, 0) == 1


def test_no_condition_on_the_index():
    total = Sum(1 / (k * (k + x)), (k, 1, oo)).doit()
    assert total.free_symbols == {x}
    assert not total.args[0].cond.has(k)
    assert abs(total.subs(x, 1).evalf() - 1) < 1e-14
    assert total.subs(x, 0) == pi**2 / 6


@pytest.mark.timeout(20)
@pytest.mark.parametrize("step, start", [(3, 1), (3, 2), (4, 1), (4, 3)])
def test_no_gap_at_a_polar_number(step, start):
    x, k = symbols("x k")
    form = Sum(x**k / (step * k + start), (k, 0, oo)).doit()
    assert not any(relation.has(exp_polar) for relation in form.atoms(Relational))
    for value in (Rational(1, 2), Rational(-1, 2), Rational(1, 3) + I / 4):
        terms = sum(complex(value) ** j / (step * j + start) for j in range(200))
        found = form.subs(x, value).replace(exp_polar, exp)
        assert abs(complex(N(found)) - terms) < 1e-12
    # Zero is a gap, at which the first term is the sum.
    assert form.subs(x, 0).doit() == Rational(1, start)
