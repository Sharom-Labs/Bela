"""A NonElementaryIntegral is a proof: never for a derivative of an elementary F.

T0722. The parametric Risch DE in the hyperexponential Liouvillian case took
the logarithmic derivative of the wrong monomial (SymPy 1.14 bug), limited
integration returned a wrong solution, and risch_integrate then certified
the remainder as non-elementary.
"""

import pytest
import sympy_bela.sympy as S
from hypothesis import given
from hypothesis import strategies as st
from sympy_bela import integrate_many
from sympy_bela.sympy.integrals.prde import (
    limited_integrate,
    param_rischDE,
    prde_cancel_liouvillian,
)
from sympy_bela.sympy.integrals.risch import (
    DifferentialExtension,
    NonElementaryIntegral,
    derivation,
    risch_integrate,
)

x = S.Symbol("x")


def exactly_zero(e):
    """An exact zero test for sums of exp/log monomials over Q(x)."""
    e = S.expand(S.powsimp(S.expand(e)))
    return S.cancel(e) == 0


def assert_integrates_back(f):
    result = risch_integrate(f, x)
    assert not result.has(NonElementaryIntegral)
    assert exactly_zero(S.diff(result, x) - f)


def test_fricas_159_derivative_is_integrated():
    u = S.exp((S.exp(x) + 1) / S.exp(x))
    assert_integrates_back(S.diff(x * u * S.log(u + 1), x))


def test_fricas_169_derivative_is_integrated():
    u = S.exp(S.exp(x) ** 2 + S.exp(x))
    assert_integrates_back(S.diff(u / S.exp(x) * S.log(u + 1), x))


def _solutions(h, A, m):
    for v in A.nullspace():
        v = [vi.as_expr() for vi in v]
        yield v[:m], sum(d * hi.as_expr() for d, hi in zip(v[m:], h))


@pytest.mark.parametrize(
    "dt, b, q, n",
    [
        # D(x*t) = (1 + x)*t for t = exp(x): the degree-1 coefficient.
        ("t", 0, ["x*t"], 1),
        ("t", 1, ["x*t**2 + t"], 2),
        ("-t", 0, ["1"], 0),
        ("2*x*t", 1, ["t**2", "x*t + 1"], 2),
    ],
)
def test_liouvillian_cancellation_solutions_solve_the_equation(dt, b, q, n):
    t = S.Symbol("t")
    de = DifferentialExtension(
        extension={"D": [S.Poly(1, x), S.Poly(S.sympify(dt), t)]}
    )
    b = S.Poly(b, t, domain="QQ(x)")
    Q = [S.Poly(S.sympify(qi), t, domain="QQ(x)") for qi in q]
    h, A = prde_cancel_liouvillian(b, Q, n, de)
    for cs, p in _solutions(h, A, len(Q)):
        Dp = derivation(S.Poly(p, t), de).as_expr() if p != 0 else 0
        rhs = sum(ci * qi.as_expr() for ci, qi in zip(cs, Q))
        assert S.cancel(Dp + b.as_expr() * p - rhs) == 0


def test_liouvillian_cancellation_finds_the_solution():
    # Dp + p = x*t**2 + t with Dt = t: p = x*t**2/3 - t**2/9 + t/2.
    t = S.Symbol("t")
    de = DifferentialExtension(extension={"D": [S.Poly(1, x), S.Poly(t, t)]})
    b = S.Poly(1, t, domain="QQ(x)")
    Q = [S.Poly(x * t**2 + t, t, domain="QQ(x)")]
    h, A = prde_cancel_liouvillian(b, Q, 2, de)
    assert any(cs[0] != 0 for cs, _ in _solutions(h, A, 1))


def test_param_rischDE_over_two_exponentials():
    # Dy + (2*t0 + 1)*y = c*(2*t0 - 1)*(t0 + 1)/t0 at the level of t0 = exp(x):
    # y = c/t0, from d/dx[exp(exp(2x) + exp(x))/exp(x)].
    t0 = S.Symbol("t0")
    de = DifferentialExtension(extension={"D": [S.Poly(1, x), S.Poly(t0, t0)]})
    fa, fd = S.Poly(2 * t0**2 + t0, t0), S.Poly(1, t0)
    G = [(S.Poly((2 * t0 - 1) * (t0 + 1), t0), S.Poly(t0, t0))]
    h, A = param_rischDE(fa, fd, G, de)
    sols = []
    for v in A.nullspace():
        v = [vi.as_expr() for vi in v]
        y = sum(d * (ha.as_expr() / hd.as_expr()) for d, (ha, hd) in zip(v[1:], h))
        sols.append((v[0], y))
    assert any(c != 0 for c, _ in sols)
    for c, y in sols:
        ye = y.subs(t0, S.exp(x))
        lhs = S.diff(ye, x) + (2 * S.exp(2 * x) + S.exp(x)) * ye
        rhs = c * ((2 * t0 - 1) * (t0 + 1) / t0).subs(t0, S.exp(x))
        assert exactly_zero(lhs - rhs)


# Over x, t0 = log(x), t1 with Dt1 = k*t1/(t0 + 1), clearing a repeated
# normal denominator gives a parametric RDE whose degree bound needs
# parametric_log_deriv(k/(t0 + 1), k/(t0 + 1)), where the heuristic fails.
# The full problem decides it for k = 1. For k = I it is left undecided, and
# param_rischDE guesses the bound 5. An empty answer under that guess proves
# nothing, and a vector found under it can be wrong.
_t0, _t1 = S.symbols("t0 t1")


def _guess_de_D(k=1):
    return [S.Poly(1, x), S.Poly(1 / x, _t0), S.Poly(k * _t1 / (_t0 + 1), _t1)]


def _guess_limited_integrate(f, w, k=1):
    de = DifferentialExtension(extension={"D": _guess_de_D(k)})
    fa, fd = (S.Poly(e, _t1) for e in S.fraction(S.cancel(f)))
    wa, wd = (S.Poly(e, _t1) for e in S.fraction(S.cancel(w)))
    return limited_integrate(fa, fd, [(wa, wd)], de)


_no_solution = pytest.mark.parametrize(
    "f, w",
    [
        (1 / (_t1 + 1) ** 2, 1 / (_t1 + 1)),
        (_t1 / (_t1 + 1) ** 2, 1 / (_t1 + 1)),
    ],
)


@_no_solution
def test_guessed_degree_bound_is_not_a_proof(f, w):
    with pytest.raises(NotImplementedError, match="guessed degree bound"):
        _guess_limited_integrate(f, w, S.I)


@_no_solution
def test_decided_degree_bound_is_a_proof(f, w):
    # The double pole of f at t1 = -1 forces v = +-(t0 + 1)/(t1 + 1) + ... in
    # f = Dv + c*w. The simple pole then needs c = 1 - 1/x or c = 1/x, which
    # are no constants.
    assert _guess_limited_integrate(f, w) is None


@pytest.mark.parametrize("k", [1, 4, 5, 7])
def test_limited_integrate_under_a_guessed_bound_is_right_or_declines(k):
    # f = D(t1**k) + w: the solution v = t1**k, c = 1 has degree k + 1 after
    # the denominator (t1 + 1) is cleared, inside the guess for k <= 4.
    w = 1 / (_t1 + 1) ** 2
    f = k * _t1**k / (_t0 + 1) + w
    try:
        (ya, yd), cs = _guess_limited_integrate(f, w)
    except NotImplementedError:
        assert k > 4
        return
    y = ya.as_expr() / yd.as_expr()
    de = DifferentialExtension(extension={"D": _guess_de_D()})
    dy = S.cancel(
        derivation(ya, de).as_expr() / yd.as_expr()
        - y * derivation(yd, de).as_expr() / yd.as_expr()
    )
    assert S.cancel(f - dy - cs[0].as_expr() * w) == 0


# Random elementary F from the towers of FriCAS 159 and 169: exp(R(exp(x)))
# with R rational, a logarithm of 1 plus it, and polynomial and exp(x)
# coefficients.
_u = S.exp(x)
_inner = [_u, -_u, (_u + 1) / _u, _u**2 + _u, 1 / _u, 2 * _u]
_coefficient = [S.Integer(1), x, x**2, x + 1, _u, 1 / _u, x / _u]


@given(
    inner=st.sampled_from(_inner),
    coefficient=st.sampled_from(_coefficient),
    with_log=st.booleans(),
    shift=st.integers(min_value=1, max_value=2),
)
def test_derivatives_of_tower_functions_are_never_certified_nonelementary(
    inner, coefficient, with_log, shift
):
    e = S.exp(inner)
    F = coefficient * e * (S.log(e + shift) if with_log else 1)
    f = S.diff(F, x)
    try:
        result = risch_integrate(f, x)
    except NotImplementedError:
        return  # "don't know" is always allowed
    assert not result.has(NonElementaryIntegral)
    assert exactly_zero(S.diff(result, x) - f)


# The same law over the other kind of tower: exp of a rational function of
# log(x) (exp-of-log), a logarithm of 1 or 2 plus it (log-of-exp-of-log), and
# polynomial and log(x) coefficients. (exp(x) coefficients and exp(x)*log(x)
# exponents also hold the law but take 0.1-2.5 s per case, some much
# longer: T0732.)
_v = S.log(x)
_inner_of_log = [_v**2, 1 / _v, (_v + 1) / _v, x * _v, _v / x, x + _v]
_coefficient_of_log = [S.Integer(1), x, _v, 1 / _v, x * _v]


@given(
    inner=st.sampled_from(_inner_of_log),
    coefficient=st.sampled_from(_coefficient_of_log),
    with_log=st.booleans(),
    shift=st.integers(min_value=1, max_value=2),
)
def test_derivatives_over_log_towers_are_never_certified_nonelementary(
    inner, coefficient, with_log, shift
):
    e = S.exp(inner)
    F = coefficient * e * (S.log(e + shift) if with_log else 1)
    f = S.diff(F, x)
    try:
        result = risch_integrate(f, x)
    except NotImplementedError:
        return
    assert not result.has(NonElementaryIntegral)
    assert exactly_zero(S.diff(result, x) - f)


@pytest.mark.parametrize(
    "f",
    [
        "sin(x)/x",
        "x*tan(x)",
        "sinh(x**2)",
        "x/(a + b*acos(c*x))**2",
        "(c + d*x)**m*csc(a + b*x)",
        "x**2/sqrt(exp(x) + x)",
        "sqrt(c + d*x)/(a + b*exp(x))**3",
        "1/(x*log(c*(a + b*x)**n))",
        "erf(a + b*x)/x",
        "zeta(2, x)/x",
    ],
)
def test_no_antiderivative_is_proved(f):
    f = S.sympify(f)
    for result in (risch_integrate(f, x), S.integrate(f, x, risch=True)):
        assert isinstance(result, NonElementaryIntegral)
        assert result.args[0] == f


def test_special_values_of_a_symbol_are_no_proof():
    n = S.Symbol("n", integer=True)
    with pytest.raises(NotImplementedError):
        risch_integrate(x**n * S.sin(x), x)


@pytest.mark.parametrize(
    "f",
    ["x*tan(x)**2", "1/sqrt(1 + cos(x))", "sin(log(x))", "asin(x)**2", "x*Ci(x)"],
)
def test_an_elementary_integral_is_never_called_nonelementary(f):
    try:
        result = risch_integrate(S.sympify(f), x)
    except NotImplementedError:
        return
    assert not result.has(NonElementaryIntegral)


@pytest.mark.parametrize(
    "f",
    [
        "(2**m - exp(m*log(2)))*exp(x**2)",
        "a**m*exp(x)/x - exp(m*log(a))*exp(x)/x**2",
        "(sqrt(a**2) + a)*exp(x**2)",
    ],
)
def test_a_relation_between_constants_is_no_proof(f):
    f = S.sympify(f)
    for result in (risch_integrate(f, x), S.integrate(f, x, risch=True)):
        assert not result.has(NonElementaryIntegral)


@pytest.mark.parametrize(
    "f",
    [
        # Terms of a sum that are elementary on their own.
        S.exp(x) + x * S.exp(x) * S.log(S.exp(x) - 1),
        S.log(x) * S.log(3 * x)
        + 2 * x / (x + 1)
        - x * S.exp(x) * S.log(S.log(x**2)) / (x + 1),
        # Sums of logarithms that are zero.
        (S.log(6 * x) + S.log(x) - S.log(2 * x) - S.log(3 * x)) * S.exp(x**2) + 1,
        (S.log(x + 1) + S.log(x - 1) - S.log(x**2 - 1)) * S.exp(x**2),
    ],
)
def test_no_claim_for_an_elementary_part(f):
    elementary = [
        S.exp(x) / (S.exp(x) - 1),
        S.exp(2 * x) / (S.exp(x) - 1),
        x / (x + 1),
        (S.log(6 * x) + S.log(x) - S.log(2 * x) - S.log(3 * x)) * S.exp(x**2),
        (S.log(x + 1) + S.log(x - 1) - S.log(x**2 - 1)) * S.exp(x**2),
    ]
    for result in (
        S.integrate(f, x),
        S.integrate(f, x, risch=True),
        S.integrate(f, (x, 2, 3)),
        S.Integral(f, x).doit(),
        integrate_many([(f, x)])[0],
    ):
        for claim in result.atoms(NonElementaryIntegral):
            for part in elementary:
                assert not (claim.function / part).simplify().is_number


def test_claims_that_are_proved_stay():
    for f in (S.exp(x**2) / x**2, x / (S.exp(x) + 1), S.log(x) / S.sqrt(x**2 + 1)):
        assert risch_integrate(f, x).has(NonElementaryIntegral)
