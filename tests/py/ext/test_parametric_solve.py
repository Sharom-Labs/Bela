"""Guarded affine solutions and optional definedness premises."""

import pytest
import sympy_bela.sympy as s
from hypothesis import given, settings
from hypothesis import strategies as st


def test_affine_symbolic_rhs_checks_the_slope():
    a, b, x = s.symbols("a b x")
    eq = s.Eq(a * x, b)
    (root,) = s.solve(eq, x)
    assert root.subs(a, 0) is s.nan
    assert (a * root - b).subs(a, 2) == 0
    nonzero = s.Symbol("a", nonzero=True)
    assert s.solve(s.Eq(nonzero * x, b), x) == [b / nonzero]


def test_affine_assumption_is_scoped_and_does_not_reuse_an_unconditional_answer():
    from sympy_bela.sympy.assumptions import assuming

    a, b, x = s.symbols("a b x")
    eq = a * x - b
    conditional = [s.Piecewise((b / a, s.Ne(a, 0)))]
    assert s.solve(eq, x) == conditional
    assert s.solve(eq, x, implicit=True) == conditional
    for fact in (s.Ne(a, 0), s.Q.nonzero(a), s.Q.positive(a)):
        with assuming(fact):
            assert s.solve(eq, x) == [b / a]
            assert s.solve([eq], x) == {x: b / a}
        assert s.solve(eq, x) == conditional
    positive = s.Symbol("a", positive=True)
    assert s.solve(positive * x - b, x) == [b / positive]
    real = s.Symbol("a", real=True)
    assert s.solve(real * x - b, x) == [s.Piecewise((b / real, s.Ne(real, 0)))]


@pytest.mark.parametrize(
    "coefficient,rhs,zero_at",
    [
        ("a*b", "1", {"a": 0}),
        ("a+b", "1", {"a": 1, "b": -1}),
        ("a**2", "1", {"a": 0}),
        ("a", "pi", {"a": 0}),
        ("a", "I", {"a": 0}),
        ("a", "sqrt(2)", {"a": 0}),
        ("a", "sin(b)", {"a": 0}),
        ("cosh(a)", "1", {"a": s.I * s.pi / 2}),
    ],
)
def test_affine_coefficient_guards_the_scalar_and_single_equation_system(
    coefficient, rhs, zero_at
):
    a, b, x = s.symbols("a b x")
    coefficient, rhs = map(s.sympify, (coefficient, rhs))
    eq = coefficient * x - rhs
    (root,) = s.solve(eq, x)
    assert root.subs(zero_at, simultaneous=True) is s.nan
    point = {a: 2, b: 3}
    assert (coefficient * root - rhs).subs(point, simultaneous=True) == 0
    assert s.solve([eq], x) == {x: root}


@pytest.mark.parametrize(
    "coefficient",
    [
        "1/a",
        "exp(a)",
        "sech(a)",
        "cosh(Symbol('r', real=True))",
        "2*exp(a)*sech(b)**2/a",
    ],
)
def test_affine_coefficient_with_no_zeros_on_its_domain_needs_no_guard(coefficient):
    x = s.Symbol("x")
    eq = s.sympify(coefficient) * (x - 3)
    assert s.solve(eq, x) == [3]
    assert s.solve([eq], x) == {x: 3}


@given(k=st.integers(-5, 5))
@settings(max_examples=11)
def test_affine_nonvanishing_and_homogeneous_cases_need_no_premises(k):
    x, y = s.symbols("x y")
    for equation, expected in [(s.exp(y) * (x - k), [k]), (x * s.log(y), [0])]:
        result, premises = s.solve(equation, x, bela={"conditions": True})
        assert result == expected
        assert not premises


@pytest.mark.parametrize("coefficient", ["log(a)", "a + b", "cosh(a)"])
def test_homogeneous_affine_solution_does_not_need_a_guard(coefficient):
    x = s.Symbol("x")
    assert s.solve(x * s.sympify(coefficient), x) == [0]


@given(k=st.integers(-8, 8))
@settings(max_examples=12)
def test_affine_definedness_is_reported_without_changing_the_root(k):
    x, y = s.symbols("x y")
    equation = (x + k) / y
    expected = [-k]
    assert s.solve(equation, x) == expected
    tracked = s.solve(equation, x, bela={"conditions": True})
    assert tracked.result == expected
    assert tracked.conditions == [s.Ne(y, 0)]


@pytest.mark.parametrize("options", [True, {"typo": True}, {"conditions": 1}])
def test_affine_bela_options_reject_invalid_values(options):
    x = s.Symbol("x")
    with pytest.raises(TypeError, match="bela"):
        s.solve(x - 1, x, bela=options)


def test_affine_exact_radical_cancellation_has_no_solution():
    x = s.Symbol("x")
    coefficient = s.sqrt(2) + s.sqrt(3) - s.sqrt(5 + 2 * s.sqrt(6))
    assert s.solve(coefficient * x - 1, x) == []
    assert s.solve([coefficient * x - 1], x) == []


@given(k=st.integers(-4, 4))
@settings(max_examples=9)
def test_affine_tangent_distinguishes_zeros_from_poles(k):
    a, x = s.symbols("a x")
    equation = s.tan(a) * x - 1
    tracked = s.solve(equation, x, bela={"conditions": True})
    (root,) = tracked.result
    (defined,) = tracked.conditions
    zero, pole, regular = (k * s.pi + t for t in (0, s.pi / 2, s.pi / 4))
    assert root.subs(a, zero) is s.nan
    assert defined.subs(a, zero) is s.true
    assert defined.subs(a, pole) is s.false
    assert defined.subs(a, regular) is s.true
    assert equation.subs(x, root).subs(a, regular) == 0


def test_affine_system_still_checks_the_input_denominator():
    x, y = s.symbols("x y")
    assert s.solve([(x + 1) / y, y], [x, y]) == []


@given(av=st.integers(-8, 8), bv=st.integers(-8, 8))
@settings(max_examples=20)
def test_affine_answer_guard_is_independent_of_the_input_denominator(av, bv):
    a, b, x = s.symbols("a b x")
    equation = (a * x - 1) / b
    (root,) = s.solve(equation, x)
    assert s.solve(equation, x, bela={"conditions": True}) == ([root], [s.Ne(b, 0)])
    # Only a=0 changes the answer. b=0 lies outside the equation's input
    # domain and does not narrow the returned formula or its generic branch.
    assert root.subs({a: av, b: bv}) == (s.Rational(1, av) if av else s.nan)
