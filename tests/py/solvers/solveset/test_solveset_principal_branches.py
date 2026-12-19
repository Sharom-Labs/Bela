"""Solveset must validate candidates against the original principal branch."""

import pytest
import sympy_bela.sympy as s
from hypothesis import assume, example, given
from hypothesis import strategies as st

# Inverse functions and the forward function that undoes them.
INVERSES = {
    s.asin: s.sin,
    s.acos: s.cos,
    s.atan: s.tan,
    s.acot: s.cot,
    s.asec: s.sec,
    s.acsc: s.csc,
    s.asinh: s.sinh,
    s.acosh: s.cosh,
    s.atanh: s.tanh,
    s.acoth: s.coth,
    s.asech: s.sech,
    s.acsch: s.csch,
    s.log: s.exp,
}


def _residual(e):
    return abs(complex(s.N(e, 30)))


@pytest.mark.parametrize("domain", [s.S.Reals, s.S.Complexes])
@pytest.mark.parametrize("shift", [0, 1, 2, 5])
def test_combining_principal_logs_does_not_keep_negative_candidate(domain, shift):
    x = s.Symbol("x")
    f = s.log(x - shift) + s.log(x - shift + 2)
    good, bad = shift - 1 + s.sqrt(2), shift - 1 - s.sqrt(2)
    assert s.im(f.subs(x, bad)) == 2 * s.pi
    assert s.solveset(f, x, domain) == s.FiniteSet(good)


@pytest.mark.parametrize(
    ("exponent", "target", "answer"),
    [
        (s.Rational(1, 3), -1, s.S.EmptySet),
        (s.Rational(2, 3), 1, s.FiniteSet(1)),
        (s.Rational(1, 3), 2, s.FiniteSet(8)),
    ],
)
def test_real_domain_is_not_real_root_rewrite(exponent, target, answer):
    x = s.Symbol("x")
    assert s.solveset(x**exponent - target, x, s.S.Reals) == answer


def test_valid_nonreal_argument_is_not_filtered_if_residual_is_zero():
    x = s.Symbol("x")
    assert s.solveset(s.log(x) - s.I * s.pi, x, s.S.Complexes) == s.FiniteSet(-1)


@pytest.mark.parametrize("power,target,expected", [(1, -4, ()), (2, 4, (1,))])
def test_translated_principal_powers(power, target, expected):
    x = s.Symbol("x")
    source = (x + 7) ** s.Rational(power, 3) - target
    assert s.solveset(source, x, s.S.Reals) == s.FiniteSet(*expected)


@given(
    func=st.sampled_from(sorted(INVERSES, key=str)),
    num=st.integers(-40, 40),
    den=st.integers(1, 8),
)
@example(func=s.asin, num=2, den=1)
@example(func=s.acos, num=4, den=1)
@example(func=s.acos, num=-1, den=1)
@example(func=s.atan, num=2, den=1)
@example(func=s.acosh, num=-1, den=1)
@example(func=s.asech, num=-1, den=1)
def test_real_inverse_function_roots_lie_in_its_range(func, num, den):
    """Every root of f(x) = c satisfies it, and a reachable c has a root."""
    x = s.Symbol("x")
    c = s.Rational(num, den)
    sol = s.solveset(func(x) - c, x, s.S.Reals)
    assume(isinstance(sol, s.FiniteSet))
    for r in sol:
        assert _residual(func(r) - c) < 1e-20
    candidate = INVERSES[func](c)
    if (
        candidate.is_finite
        and candidate.is_real
        and _residual(func(candidate) - c) < 1e-20
    ):
        assert sol != s.S.EmptySet


@pytest.mark.parametrize("domain", [s.S.Reals, s.S.Complexes])
@pytest.mark.parametrize(
    "lhs",
    [
        lambda x: s.asin(x) - 2,
        lambda x: s.acos(x) + 1,
        lambda x: s.atan(x) - 2,
        lambda x: s.log(x) - 2 * s.pi * s.I,
        lambda x: s.log(x) + s.pi * s.I,
        lambda x: s.log(x) - 4 * s.I,
        lambda x: s.asinh(x) - 2 * s.I,
        lambda x: s.atanh(x) - 2 * s.I,
    ],
)
def test_target_outside_principal_range_has_no_root(lhs, domain):
    x = s.Symbol("x")
    assert s.solveset(lhs(x), x, domain) == s.S.EmptySet


def test_inverse_function_target_on_bounded_domain():
    x = s.Symbol("x")
    assert s.solveset(s.Eq(s.asin(x), 2), x, s.Interval(-1, 1)) == s.S.EmptySet


def test_symbolic_target_of_restricted_inverse_keeps_range_condition():
    x, a = s.Symbol("x"), s.Symbol("a", real=True)
    sol = s.solveset(s.asin(x) - a, x, s.S.Reals)
    assert sol.subs(a, 1) == s.FiniteSet(s.sin(1))
    assert sol.subs(a, 2) == s.S.EmptySet


@pytest.mark.parametrize(
    "lhs",
    [lambda x: s.tan(x) - s.I, lambda x: s.tan(x) + s.I, lambda x: s.cot(x) - s.I],
)
def test_tan_and_cot_never_reach_plus_minus_i(lhs):
    x = s.Symbol("x")
    assert s.solveset(lhs(x), x, s.S.Complexes) == s.S.EmptySet


@pytest.mark.parametrize(
    ("lhs", "domain", "members", "non_members"),
    [
        (lambda x: s.exp(s.I * x) - 1, s.S.Reals, [0, 2 * s.pi, -4 * s.pi], [s.pi]),
        (lambda x: s.exp(s.I * x) + 1, s.S.Reals, [s.pi, -s.pi, 3 * s.pi], [0]),
        (lambda x: s.exp(2 * s.I * x) - 1, s.S.Reals, [0, s.pi, -s.pi], [s.pi / 2]),
        (lambda x: s.exp(s.I * x) - 1, s.Interval(0, 10), [0, 2 * s.pi], [4 * s.pi]),
        (lambda x: s.exp(s.I * s.pi * x) - 1, s.S.Integers, [0, 2, -4], [1]),
        (lambda x: (-1) ** x - 1, s.S.Reals, [0, 2, -4], [1, s.S.Half]),
    ],
)
def test_real_exp_inversion_keeps_the_period(lhs, domain, members, non_members):
    x = s.Symbol("x")
    sol = s.solveset(lhs(x), x, domain)
    for m in members:
        assert sol.contains(m) == s.S.true
    for m in non_members:
        assert sol.contains(m) == s.S.false


@given(
    p=st.integers(-5, 5).filter(bool),
    q=st.sampled_from([3, 5, 7]),
    shift=st.integers(-3, 3),
    num=st.integers(-6, 6),
    den=st.integers(1, 3),
)
@example(p=1, q=5, shift=0, num=-1, den=1)
@example(p=2, q=5, shift=0, num=1, den=1)
@example(p=4, q=3, shift=0, num=16, den=1)
@example(p=-2, q=3, shift=0, num=4, den=1)
def test_real_rational_power_is_the_principal_power(p, q, shift, num, den):
    """Real-domain roots of (x + shift)**(p/q) = c satisfy the principal power."""
    x = s.Symbol("x")
    c = s.Rational(num, den)
    f = (x + shift) ** s.Rational(p, q)
    sol = s.solveset(f - c, x, s.S.Reals)
    assume(isinstance(sol, s.FiniteSet))
    for r in sol:
        assert _residual(f.subs(x, r) - c) < 1e-20
    if c > 0:
        assert sol != s.S.EmptySet


@pytest.mark.parametrize(
    ("lhs", "member"),
    [
        (lambda x: s.sin(x**2), s.sqrt(s.pi)),
        (lambda x: s.cos(x**2) - 1, s.sqrt(2 * s.pi)),
    ],
)
def test_even_power_over_periodic_targets_has_only_real_members(lhs, member):
    x = s.Symbol("x")
    sol = s.solveset(lhs(x), x, s.S.Reals)
    assert sol.contains(member) == s.S.true
    assert sol.contains(-member) == s.S.true
    assert sol.contains(s.I * member) == s.S.false


@given(
    a=st.integers(-4, 4),
    b=st.integers(-4, 4),
    c=st.integers(1, 9),
    domain=st.sampled_from(["Reals", "Complexes"]),
)
@example(a=0, b=-2, c=3, domain="Reals")
@example(a=0, b=2, c=3, domain="Complexes")
def test_log_sum_roots_satisfy_the_uncombined_equation(a, b, c, domain):
    """log(x+a) + log(x+b) = log(c): combining the logs must not add roots."""
    x = s.Symbol("x")
    f = s.log(x + a) + s.log(x + b) - s.log(c)
    sol = s.solveset(f, x, getattr(s.S, domain))
    assume(isinstance(sol, s.FiniteSet))
    for r in sol:
        assert _residual(f.subs(x, r)) < 1e-20


def test_log_sum_with_constant_target_keeps_only_the_valid_root():
    x = s.Symbol("x")
    f = s.log(x) + s.log(x - 2) - 1
    assert s.solveset(f, x, s.S.Reals) == s.FiniteSet(1 + s.sqrt(1 + s.E))


def test_symbolic_complex_log_target_keeps_principal_strip_condition():
    x, a = s.Symbol("x"), s.Symbol("a")
    sol = s.solveset(s.log(x) - a, x, s.S.Complexes)
    assert sol.subs(a, 1) == s.FiniteSet(s.E)
    assert sol.subs(a, s.I * s.pi) == s.FiniteSet(-1)
    assert sol.subs(a, 2 * s.pi * s.I) == s.S.EmptySet
    assert sol.subs(a, -s.I * s.pi) == s.S.EmptySet


@pytest.mark.parametrize("power", [-1, -2, -s.Rational(1, 2)])
@pytest.mark.parametrize("func", [s.sin, s.tan, lambda u: s.cos(u) - 1])
def test_zero_is_no_value_of_a_negative_power(func, power):
    x = s.Symbol("x")
    sol = s.solveset(func(x**power), x, s.S.Reals)
    for n in (1, 2):
        assert sol.contains((2 * n * s.pi) ** (1 / s.sympify(power))) == s.S.true
    for part in sol.args if isinstance(sol, s.Union) else [sol]:
        # Every member is finite, also the one of n = 0.
        base = part.base_sets[0]
        members = [part.lamda(v) for v in (0, 1, 2) if base.contains(v) is s.S.true]
        assert all(m.is_finite for m in members)


@given(
    base=st.sampled_from([s.S(2), s.S(3), s.Rational(1, 2), s.pi]),
    scale=st.sampled_from([1, 2, -1, s.Rational(1, 3)]),
    angle=st.sampled_from([0, s.pi, s.pi / 2, 2 * s.pi / 3]),
)
def test_constant_to_a_nonreal_power_keeps_the_period(base, scale, angle):
    x = s.Symbol("x")
    target = s.expand_complex(s.exp(s.I * angle))
    sol = s.solveset(base ** (s.I * scale * x) - target, x, s.S.Reals)
    for n in (-1, 0, 2):
        assert sol.contains((angle + 2 * n * s.pi) / (scale * s.log(base))) is s.S.true
    middle = (angle + s.pi) / (scale * s.log(base))
    assert sol.contains(middle) is s.S.false


def test_constant_to_a_complex_power_has_one_real_root():
    x = s.Symbol("x")
    assert s.solveset(2 ** ((1 + s.I) * x) - 1, x, s.S.Reals) == s.FiniteSet(0)


y = s.Symbol("y")


@pytest.mark.parametrize(
    ("f", "inside", "outside"),
    [
        (lambda x: s.log(x**2) - 2 * s.log(x), [2, 1 + s.I], [-1, -1 - s.I]),
        (lambda x: s.log(x) - s.log(-x) - s.I * s.pi, [-1, s.I], [1]),
        (lambda x: s.log(x) - s.log(-x) + s.I * s.pi, [1], [-1]),
        (lambda x: s.log(x * (x - 2)) - s.log(x) - s.log(x - 2), [3], [-1]),
        (lambda x: s.log(x) + s.log(1 / x), [2, s.I], [-1]),
        (lambda x: s.log(x) + s.log(x - 1) - s.log(6), [3], [-2]),
        (lambda x: s.log(x) + s.log(x - 1) - s.log(6) - 2 * s.I * s.pi, [-2], [3]),
        (lambda x: (s.log(x) + s.log(y) - s.log(x * y)).subs(y, -1), [-s.I], [-2]),
        (lambda x: (s.log(x) + s.log(y) - s.log(x * y)).subs(y, 3), [2], []),
    ],
)
def test_combined_logarithms_keep_exactly_the_roots(f, inside, outside):
    x = s.Symbol("x")
    sol = s.solveset(f(x), x)
    for point in inside:
        assert sol.contains(point) is not s.S.false
        assert _residual(f(x).subs(x, point)) < 1e-20
    for point in outside:
        assert sol.contains(point) is not s.S.true
        assert _residual(f(x).subs(x, point)) > 1


def test_logarithmic_identity_with_a_parameter_is_not_empty():
    x = s.Symbol("x")
    sol = s.solveset(s.log(x) + s.log(y) - s.log(x * y), x)
    assert sol != s.S.EmptySet
    assert sol.subs(y, 3).contains(2) is not s.S.false


def test_solve_does_not_report_an_identity_as_no_solution():
    x = s.Symbol("x")
    with pytest.raises(NotImplementedError):
        s.solve(s.log(x**2) - 2 * s.log(x), x)


def _with_parameter(x, a):
    return {
        "sqrt": s.sqrt(x) - a,
        "root": x ** s.Rational(1, 3) - a,
        "scaled root": a * s.sqrt(x) - 1,
        "asin": s.asin(x) - a,
        "acos": s.acos(x) - a,
        "atan": s.atan(x) - a,
        "asinh": s.asinh(x) - a,
        "acosh": s.acosh(x) - a,
        "asin of a square": s.asin(x**2) - a,
        "log of a square": s.log(x**2) - a,
        "sum of logs": s.log(x) + s.log(x - a),
    }


@given(
    name=st.sampled_from(sorted(_with_parameter(y, y))),
    re=st.integers(-8, 8),
    im=st.sampled_from([0, 0, 1, -3, 5]),
)
@example(name="sqrt", re=-2, im=0)
@example(name="asin", re=4, im=0)
@example(name="acos", re=8, im=0)
@example(name="sum of logs", re=0, im=0)
def test_parametric_inverse_agrees_with_the_number(name, re, im):
    x, a = s.Symbol("x"), s.Symbol("a")
    f = _with_parameter(x, a)[name]
    value = s.Rational(re, 2) + s.I * im
    assume(value or name != "scaled root")
    sol = s.solveset(f, x).subs(a, value)
    # The only possible roots are those of the unconditional formula.
    while isinstance(sol, s.ConditionSet):
        sol = sol.base_set
    assume(isinstance(sol, s.FiniteSet))
    answer = s.solveset(f, x).subs(a, value)
    for candidate in sol:
        holds = _residual(f.subs({a: value, x: candidate})) < 1e-15
        assert answer.contains(candidate) is not (s.S.false if holds else s.S.true)


def test_equal_exponentials_keep_every_complex_period_but_only_the_real_zero():
    x = s.Symbol("x")
    equation = 2**x - 3**x
    result = s.solveset(equation, x)
    assert result.base_sets == (s.S.Integers,)
    period = 2 * s.pi * s.I / s.log(s.Rational(3, 2))
    assert (result.lamda(1) / period).simplify() in (-1, 1)
    for n in (-2, 0, 1):
        assert abs(complex(equation.subs(x, result.lamda(n)).evalf(70))) < 1e-65
    assert s.solveset(equation, x, s.S.Reals) == s.FiniteSet(0)
