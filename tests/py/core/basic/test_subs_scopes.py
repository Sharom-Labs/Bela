"""Substitution respects bound variables: `subs` in the dialect and
`substitute` in the native API. A symbol means the free symbol of that name,
so the variable of a binder is never replaced, and a replacement that
mentions it doesn't become it."""

from fractions import Fraction

import pytest
from hypothesis import given
from hypothesis import strategies as st
from sympy_bela import sympy as sp
from sympy_bela.sympy import stats

X, Y, Z, T = sp.symbols("x y z t")
F = sp.Function("F")


def value(e, at):
    """The value of `e` at the numbers `at`, read off its structure. An
    integral is Simpson's rule and a derivative a difference quotient: what
    matters is that each is some function of its body and limits."""
    head, args = type(e).__name__, e.args

    def inside(variable, number, body=None):
        return value(args[0] if body is None else body, at | {variable: number})

    if e.is_Symbol:
        return at[e]
    if e.is_Rational:
        return Fraction(int(e.p), int(e.q))
    if head == "Add":
        return sum(value(a, at) for a in args)
    if head == "Mul":
        total = Fraction(1)
        for a in args:
            total *= value(a, at)
        return total
    if head == "Pow":
        return value(args[0], at) ** int(args[1])
    if head == "F":
        a, b = (value(a, at) for a in args)
        return 7 * a**2 + 11 * b + 13 * a * b
    if head == "Limit":
        return inside(args[1], value(args[2], at))
    if head == "LaplaceTransform":
        s = value(args[2], at)
        return sum(inside(args[1], k) * (s + k) for k in range(3))
    if head == "Lambda":
        return inside(args[0][0], 5, args[1])
    if head == "ConditionSet":
        return value(args[1].lhs, at | {args[0]: 5}) - value(
            args[1].rhs, at | {args[0]: 5}
        )
    if head == "Subs":
        at = dict(at)
        for variable, point in reversed(list(zip(args[1], args[2]))):
            at[variable] = value(point, at)
        return value(args[0], at)
    if head == "Derivative":
        variable, order = args[1]
        if len(args) > 2 or order != 1:
            rest = [(variable, order - 1)] if order != 1 else []
            inner = sp.Derivative(args[0], *rest, *args[2:], evaluate=False)
        else:
            inner = args[0]
        here = at[variable]
        return (
            inside(variable, here + 1, inner) - inside(variable, here - 1, inner)
        ) / 2
    # Sum, Product and Integral, with the outermost limit last.
    *inner, limit = args[1:]
    body = e.func(args[0], *inner) if inner else args[0]
    variable = limit[0]
    if len(limit) == 3:
        low, high = value(limit[1], at), value(limit[2], at)
    else:
        low, high = Fraction(0), value(limit[-1], at)
    if head == "Integral":
        ends = inside(variable, low, body) + inside(variable, high, body)
        middle = inside(variable, (low + high) / 2, body)
        return (high - low) * (ends + 4 * middle) / 6
    terms = [
        inside(variable, low + k, body) for k in range(max(0, int(high - low) + 1))
    ]
    if head == "Sum":
        return sum(terms, Fraction(0))
    assert head == "Product"
    total = Fraction(1)
    for term in terms:
        total *= term
    return total


AT = {X: Fraction(2), Y: Fraction(3), Z: Fraction(1), T: Fraction(4)}


def check(e, replacements, got):
    """`got` is `e` at other numbers: those the replacements have at AT."""
    put = {old: value(new, AT) for old, new in replacements.items()}
    assert value(got, AT) == value(e, AT | put), (e, replacements, got)


BINDERS = {
    "integral": sp.Integral(F(X, Y), (X, 0, Z)),
    "antiderivative": sp.Integral(F(X, Y), X),
    "antiderivative-at": sp.Integral(F(X, Y), (X, Z)),
    "double-integral": sp.Integral(F(X, Y) * T, (X, 0, Y), (Y, 0, Z)),
    "sum": sp.Sum(F(X, Y), (X, 1, Z)),
    "product": sp.Product(F(X, Y), (X, 1, Z)),
    "limit": sp.Limit(F(X, Y), X, Z),
    "derivative": sp.Derivative(F(X, Y), X),
    "second-derivative": sp.Derivative(F(X, Y), X, Y),
    "substitution": sp.Subs(F(X, Y), X, Z),
    "two-substitutions": sp.Subs(F(X, Y), (X, Y), (Z, T)),
    "transform": sp.LaplaceTransform(F(X, Y), X, Z),
    "lambda": sp.Lambda(X, F(X, Y)),
    "set-builder": sp.ConditionSet(X, F(X, Y) < X, sp.S.Reals),
}


@pytest.mark.parametrize("new", [X, Y, Z, X + 1, sp.Integer(2)], ids=str)
@pytest.mark.parametrize("old", [X, Y, Z, T], ids=str)
@pytest.mark.parametrize("e", BINDERS.values(), ids=BINDERS)
def test_every_binder(e, old, new):
    check(e, {old: new}, e.subs(old, new))
    check(e, {old: new}, e.subs({old: new}, simultaneous=True))


_leaf = st.sampled_from([X, Y, Z, T, sp.Integer(1), sp.Integer(2)])
_variable = st.sampled_from([X, Y])


def _limits(build):
    return lambda body, variable, upper: build(body, (variable, 1, upper))


def _derivative(body, variable):
    return sp.Derivative(F(body, variable), variable, evaluate=False)


def _limit(body, variable, point):
    return sp.Limit(body, variable, Z if point == variable else point)


def _subs(body, points):
    return sp.Subs(body, (X, Y), points)


_nested = st.recursive(
    _leaf,
    lambda inner: st.one_of(
        st.builds(lambda a, b: a + b, inner, inner),
        st.builds(F, inner, inner),
        st.builds(_limits(sp.Integral), inner, _variable, _leaf),
        st.builds(_limits(sp.Sum), inner, _variable, _leaf),
        st.builds(sp.Integral, inner, _variable),
        st.builds(_derivative, inner, _variable),
        st.builds(_limit, inner, _variable, _leaf),
        st.builds(_subs, inner, st.tuples(_leaf, _leaf)),
        st.builds(sp.LaplaceTransform, inner, _variable, _leaf),
    ),
    max_leaves=5,
)
_replacement = st.sampled_from(
    [X, Y, Z, X + Y, X * Z + 1, sp.Integer(0), sp.Integer(3)]
)


@given(_nested, st.sampled_from([X, Y, Z]), _replacement)
def test_a_substitution_has_the_value_at_the_replacement(e, old, new):
    check(e, {old: new}, e.subs(old, new))


@given(_nested, _replacement, _replacement)
def test_simultaneous_substitution(e, first, second):
    both = {X: first, Y: second}
    check(e, both, e.subs(both, simultaneous=True))


def test_the_variable_keeps_its_name_unless_it_would_capture():
    e = sp.Integral(X * Y, (X, 0, Z))
    assert e.subs(Y, Z) == sp.Integral(X * Z, (X, 0, Z))
    assert e.subs(Z, X) == sp.Integral(X * Y, (X, 0, X))
    assert e.subs(X, 2) == e
    assert sp.Limit(X * Y, X, Z).subs(X, 2) == sp.Limit(X * Y, X, Z)
    # `Limit` doesn't take its variable in the target.
    assert sp.Limit(X * Y, X, Z).subs(Z, X).doit() == X * Y
    assert sp.Derivative(F(X, Y), X).subs(X, 2) == sp.Subs(
        sp.Derivative(F(X, Y), X), X, 2
    )


def test_a_renamed_variable_keeps_its_assumptions():
    n, m = sp.Symbol("n", integer=True, positive=True), sp.Symbol("m")
    e = sp.Sum(m**n, (n, 1, 5)).subs(m, n)
    variable = e.variables[0]
    assert variable != n and variable.name == "n"
    assert variable.is_integer and variable.is_positive
    assert e.free_symbols == {n}


def test_the_same_substitution_gives_the_same_answer():
    e = sp.Integral(X * Y, (X, 0, Z))
    assert e.subs(Y, X) == e.subs(Y, X)
    # That dummy is a symbol like any other: another one steps aside for it.
    dummy = e.subs(Y, X).variables[0]
    again = e.subs(Y, dummy)
    assert again.free_symbols == {dummy, Z}
    check(e, {Y: T}, again.subs(dummy, T))


def test_a_function_value_is_replaced_where_its_variable_is_bound():
    # f(x) -> x**2 says what the function is: x there is the variable.
    f = sp.Function("f")
    for e, want in [
        (sp.Integral(f(X), (X, 0, 1)), sp.Integral(X**2, (X, 0, 1))),
        (sp.Limit(f(X), X, 0), sp.Limit(X**2, X, 0)),
        (sp.Lambda(X, f(X)), sp.Lambda(X, X**2)),
    ]:
        assert e.subs(f(X), X**2) == want
    # Not the x of another replacement.
    e = sp.Integral(F(X, 1) * Y, (X, 0, Z))
    at = {F(X, 1): X**2, Y: X}
    assert e.subs(at, simultaneous=True).doit() == X * Z**3 / 3


def test_an_expression_in_the_variable_is_not_free():
    e = sp.Lambda(X, X + Y)
    assert e.subs(X + Y, Z) == e
    e = sp.Integral(sp.sin(X) * Y, (X, 0, 1))
    assert e.subs(sp.sin(X), 2) == e
    assert e.subs(Y, sp.sin(X)).subs(X, 0).doit() == 0


def test_set_builder_conditions():
    e = sp.ConditionSet(X, Y < X, sp.S.Reals)
    assert e.subs(Y, 2) == sp.ConditionSet(X, sp.Lt(2, X), sp.S.Reals)
    assert e.subs(Y, Z + 1) == sp.ConditionSet(X, Z + 1 < X, sp.S.Reals)
    assert (5 in e.subs(Y, X).subs(X, 4)) and (5 not in e.subs(Y, X).subs(X, 6))


def test_sequence_formulas():
    e = sp.SeqFormula(X * Y, (X, 0, Z))
    assert e.subs(X, 2) == e
    assert e.subs({Z: 5, Y: X}).coeff(3) == 3 * X
    assert e.subs(Z, 4) == sp.SeqFormula(X * Y, (X, 0, 4))
    assert sp.SeqPer((X, Y), (X, 0, 4)).subs(Y, X).coeff(1) == X


def test_applying_a_lambda_does_not_capture():
    e = sp.Lambda(X, X + sp.Integral(X * T, (T, 0, 1)))
    assert e(T).doit() == 3 * T / 2
    e = sp.Lambda(X, X + sp.Integral(X * T, (X, 0, 1)))
    assert e(2).doit() == 2 + T / 2


def test_a_function_is_replaced_without_capture():
    t = sp.Lambda(T, T * X)
    e = sp.Integral(sp.Function("f")(X), (X, 0, 1))
    assert e.subs(sp.Function("f"), t).doit() == X / 2
    e = sp.Derivative(sp.Function("f")(X), X)
    assert e.subs(sp.Function("f"), t).doit() == X
    e = sp.Integral(sp.Function("f")(X), (X, 0, 1))
    assert e.subs(sp.Function("f"), sp.Lambda(T, T * Y)) == sp.Integral(
        X * Y, (X, 0, 1)
    )


def test_a_derivative_by_a_function_stays_in_scope():
    f = sp.Function("f")(X)
    e = sp.Integral(f**2, (X, 0, 1))
    assert e.diff(f) == sp.Integral(2 * f, (X, 0, 1))


def test_an_indefinite_integral_at_a_function_of_its_variable():
    f, g = sp.Function("f"), sp.Function("g")
    e = sp.Integral(g(X), X)
    assert e.subs(X, f(X)) == sp.Integral(g(X), (X, f(X)))


def test_a_random_symbol_is_one_variable():
    x = stats.Poisson("X", 1)
    y = stats.Poisson("Y", x)
    # `y` is made from `x` but does not mention it.
    e = sp.Sum(x * Z, (x, 0, 2))
    assert e.subs(Z, y) == sp.Sum(x * y, (x, 0, 2))


f, g, h = sp.symbols("f g h", cls=sp.Function)


def test_a_function_is_replaced_where_applications_are_variables():
    # https://github.com/Sharom-Labs/Bela/issues/1
    e = sp.ConditionSet(f(X), f(X) < g(X))
    assert e.subs(f, g).dummy_eq(e)
    assert e.subs(g, f).dummy_eq(sp.ConditionSet(T, sp.Lt(T, f(X))))
    assert e.subs(g, h) == sp.ConditionSet(f(X), f(X) < h(X))
    assert e.subs(f, sp.sin).dummy_eq(e)
    assert e.subs(f, sp.Lambda(T, g(T))).dummy_eq(e)
    e = sp.ConditionSet(f(X), f(X) < g(Y), sp.Interval(0, f(X)))
    assert e.subs(g, sp.Lambda(T, f(X) + T)).dummy_eq(
        sp.ConditionSet(T, sp.Lt(T, f(X) + Y), sp.Interval(0, f(X)))
    )
    assert e.subs(f, g).args[2] == sp.Interval(0, g(X))


def test_a_variable_that_captures_nothing_keeps_its_form():
    e = sp.ConditionSet(f(X), f(X) < f(Y))
    assert e.subs(f, g) == sp.ConditionSet(g(X), g(X) < g(Y))
    e = sp.Derivative(f(X) ** 2 * h(X), f(X))
    assert e.subs(f, g) == sp.Derivative(g(X) ** 2 * h(X), g(X))


@pytest.mark.parametrize(
    "body",
    [
        f(X) * g(X),
        f(X) ** 2 * g(X) ** 3 + g(X) * h(X),
        f(X) * g(Y) + g(X) ** 2 * f(X),
        f(X) * sp.sin(X) * g(X),
    ],
)
@pytest.mark.parametrize(
    ("old", "new"),
    [(f, g), (g, f), (f, sp.sin), (g, sp.Lambda(T, f(T) + T)), (f, sp.Lambda(T, T**2))],
)
def test_evaluations_and_derivatives_by_an_application(body, old, new):
    # The same with a symbol as the variable, which nothing can capture.
    free = body.subs(f(X), T)
    e = sp.Subs(body, f(X), Z)
    want = free.subs(T, Z).subs(old, new)
    assert sp.expand(e.subs(old, new).doit() - want) == 0
    e = sp.Derivative(body, f(X))
    want = free.diff(T).subs(T, f(X)).subs(old, new)
    assert sp.expand(e.subs(old, new).doit() - want) == 0


def test_derivatives_of_the_variable_stay():
    speed = f(X).diff(X)
    e = sp.Derivative(f(X) * g(X) * speed, f(X))
    assert e.subs(g, f).doit() == f(X) * speed
    assert e.subs(f, g).doit() == g(X) * g(X).diff(X)
    e = sp.Derivative(f(X) * g(X).diff(X), f(X))
    assert e.subs(f, g).doit() == g(X).diff(X)
    e = sp.Derivative(f(X) * h(f(X), g(X)), f(X))
    got = e.subs(f, g).subs(h, sp.Lambda((T, Y), T**2 * Y**3)).doit()
    assert got == 3 * g(X) ** 5


def test_two_variables_that_become_one():
    e = sp.Derivative(f(X) ** 2 * g(X) ** 3, f(X), g(X))
    assert e.subs(f, g).doit() == 6 * g(X) ** 3
    e = sp.Derivative(h(f(X), g(X)), f(X), g(X))
    got = e.subs(f, g).subs(h, sp.Lambda((T, Y), T**2 * Y**3)).doit()
    assert got == 6 * g(X) ** 3
