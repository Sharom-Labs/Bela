"""integrate: normal forms of the integrand (T0724).

When the Risch algorithm cannot take an integrand as written, integrate
tries exact rewrites: exp(c*log(w) + r) as w**c*exp(r), log(u + sqrt(u**2 +
1)) as asinh(u), and x = t**L when the only algebraic elements are powers
x**(p/q). Every answer must differentiate back to the integrand, including
at complex points (the rewrites hold on principal branches).
"""

import pytest
from hypothesis import example, given, strategies as st

import sympy_bela.sympy as S

x = S.Symbol("x")
b, v = S.symbols("b v")

# Points off the branch cuts of log and of the principal roots.
POINTS = [
    S.Rational(7, 5),
    S.Rational(3, 2) + S.I / 3,
    S.Rational(-1, 2) + S.I,
    3 - 2 * S.I,
]


def assert_antiderivative(F, f, subs=None):
    assert not F.has(S.Integral)
    gap = S.diff(F, x) - f
    for p in POINTS:
        values = {x: p, **(subs or {})}
        assert abs(S.N(gap.subs(values), 30)) < S.Float("1e-20"), p


@pytest.mark.slow
def test_fricas_408_exp_of_symbolic_power_log():
    f = x * S.exp(-b * x**2 + b + (v - 1) * S.log(b * x**2 - b))
    F = S.integrate(f, x)
    assert F.has(S.uppergamma)
    assert_antiderivative(F, f, {b: S.Rational(3, 7), v: S.Rational(5, 3)})


def test_fricas_140_rational_power_of_x():
    f = ((x - 3) * S.log(x) + 4 * x**2) * S.exp(1 / x + S.log(x) / 3) / x**2
    F = S.integrate(f, x)
    assert not F.free_symbols - {x}
    assert_antiderivative(F, f)


def test_charlwood_22_asinh_written_as_a_logarithm():
    f = x * S.atan(x) * S.log(x + S.sqrt(x**2 + 1)) / S.sqrt(x**2 + 1)
    assert_antiderivative(S.integrate(f, x), f)


@pytest.mark.slow
@given(
    p=st.integers(min_value=1, max_value=5),
    q=st.sampled_from([2, 3, 4]),
    shape=st.sampled_from(["exp", "log", "exp_inverse"]),
    k=st.integers(min_value=-1, max_value=2),
)
def test_derivatives_with_rational_powers_integrate_back(p, q, shape, k):
    r = x ** S.Rational(p, q)
    if shape == "exp":
        F = x**k * S.exp(r)
    elif shape == "log":
        F = r * S.log(x) ** 2 + x**k * r
    else:
        F = r * S.exp(1 / x) * (S.log(x) + k)
    f = S.diff(F, x)
    G = S.integrate(f, x)
    if G.has(S.Integral):
        return  # declining is allowed; a wrong answer is not
    assert_antiderivative(G, f)


# Fixed cases: each integrates in well under 0.1 s. The shapes with
# w = b*x**2 - b and a >= 2 stay unevaluated after seconds of work (T0731).
@pytest.mark.parametrize(
    "c, w, a",
    [
        (v - 1, x + 1, 2),
        (S.Rational(1, 3), x + 1, 1),
        (S.Rational(1, 3), b * x**2 - b, 1),
    ],
)
def test_exp_of_log_rewrite_keeps_the_value(c, w, a):
    f = S.diff(w, x) * S.exp(-a * w + c * S.log(w))
    G = S.integrate(f, x)
    assert_antiderivative(G, f, {v: S.Rational(9, 7), b: S.Rational(3, 5)})


def check_atan_of_x_times_quadratic_radical(a, b, c):
    f = S.atan(c * x * S.sqrt(a + b * x**2))
    F = S.integrate(f, x)
    assert not F.has(S.Integral)
    assert F.free_symbols <= {x}
    derivative = S.diff(F, x)
    for point in (S.Rational(1, 4), (1 + S.I) / 3, (-2 + S.I) / 3):
        # Evaluate separately: an exact zero can exhaust evalf's precision
        # budget when it has to resolve cancellation in the residual.
        actual = derivative.subs(x, point).evalf(35)
        expected = f.subs(x, point).evalf(35)
        assert abs(complex(actual - expected)) < 1e-20


@pytest.mark.slow
@given(
    a=st.integers(1, 6),
    b=st.integers(-6, -1),
    c=st.sampled_from([-3, -1, 1, 2]),
)
@example(a=1, b=-3, c=-3)
def test_atan_of_x_times_quadratic_radical_integrates_back(a, b, c):
    check_atan_of_x_times_quadratic_radical(a, b, c)


def test_charlwood_49_atan_of_x_times_quadratic_radical():
    check_atan_of_x_times_quadratic_radical(1, -1, 1)


@pytest.mark.parametrize("n", [1, 2, 5])
def test_meijer_expint_integer_order_integrates_on_the_principal_sheet(n):
    from time import perf_counter

    start = perf_counter()
    answer = S.integrate(S.expint(n, x), x, meijerg=True)
    elapsed = perf_counter() - start
    assert not answer.has(S.Integral)
    assert elapsed < 0.06
    # Convert the polar Ei to E1 before numerical evaluation: direct Ei
    # evaluation on the upper-half-plane sheet loses its winding (T0783).
    derivative = answer.rewrite(S.expint).expand().diff(x)
    for point in (S.Rational(2, 3), 1 + S.I, 2 - 3 * S.I / 4):
        value = (derivative - S.expint(n, x)).subs(x, point).evalf(35)
        assert abs(complex(value)) < 1e-25


def test_nested_exponential_polynomial_integral():
    # Stack Overflow q40612207: both finite integrations should return a
    # closed form without requiring the caller to expand the outer product.
    t, u, v = S.symbols("t u v")
    inner = S.integrate((1 - S.exp(v - t)) ** 2 * S.exp(-v), (v, 0, t))
    outer = S.integrate(
        inner.subs(t, t - u) * (1 - S.exp(u - t)) * S.exp(-u), (u, 0, t)
    )
    expected = (
        1
        + (S.S.Half - t - t**2) * S.exp(-t)
        - (2 * t + 1) * S.exp(-2 * t)
        - S.exp(-3 * t) / 2
    )
    assert not outer.has(S.Integral)
    assert (outer - expected).expand() == 0
