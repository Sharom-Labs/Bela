"""Independent, live, bounded recurrence structural and residual comparisons."""

import random
from fractions import Fraction

import sympy_bela.sympy as sympy_bela
import pytest
import sympy
from hypothesis import given, settings
from hypothesis import strategies as st


def namespace(m):
    ns = {
        k: getattr(m, k)
        for k in (
            "rsolve",
            "rsolve_poly",
            "rsolve_ratio",
            "rsolve_hyper",
            "factorial",
            "Eq",
            "sin",
            "sqrt",
            "Rational",
        )
    }
    ns.update(zip(("n", "a", "b"), m.symbols("n a b", integer=True), strict=True))
    ns["y"] = m.Function("y")
    return ns


def structure(m, value):
    if value is None:
        return None
    if isinstance(value, (list, tuple)):
        return (type(value).__name__, [structure(m, x) for x in value])
    return (m.srepr(value), [structure(m, x) for x in value.args])


CASES = [
    "rsolve_poly([-1,1],n**8+n**3,n)",
    "rsolve_poly([-n-4,n],0,n,symbols=True)",
    "rsolve_poly([-1,3,-3,1],0,n,shift=5,symbols=True)",
    "rsolve_poly([-n-1,n],1,n,symbols=True)",
    "rsolve_poly([-a,1],n**2,n,symbols=True)",
    "rsolve_poly([0,1],n**3,n)",
    "rsolve_poly([-1,1],1/n,n)",
    "rsolve_poly([n,-n],0,n,symbols=True)",
    "rsolve_poly([-1,1],sin(n),n)",
    "rsolve_poly([-1,1],n**4,n,shift=-2,symbols=True)",
    "rsolve_poly([1],n,n)",
    "rsolve_hyper([0,1],0,n)",
    "rsolve_hyper([-1,1,0],0,n)",
    "rsolve(y(n+2)-y(n+1),y(n))",
    "rsolve_ratio([-n,n+1],0,n,symbols=True)",
    "rsolve_ratio([-n,n+2],n,n,symbols=True)",
    "rsolve_ratio([-1,1],1/n,n)",
    "rsolve_ratio([-a,1],n,n,symbols=True)",
    "rsolve_hyper([1,-2,1],0,n,symbols=True)",
    "rsolve_hyper([-a,1],0,n,symbols=True)",
    "rsolve_hyper([-n-1,1],0,n,symbols=True)",
    "rsolve_hyper([-1,n+1],0,n,symbols=True)",
    "rsolve_hyper([-1,1],factorial(n),n)",
    "rsolve_hyper([-1,1],2**n+3**n,n)",
    "rsolve_hyper([-1,1],sin(n),n)",
    "rsolve(y(n+1)-2*y(n)-n,y(n),[1])",
    "rsolve(Eq(y(n),y(n-1)+y(n-2)),y(n),{y(0):0,y(1):5})",
    "rsolve(y(n+2)-2*y(n+1)+y(n),y(n),{0:2,1:5})",
    "rsolve(y(n+2)-2*y(n+1)+y(n),y(n),{0:2})",
    "rsolve(y(n)-y(n-1)-2,y(n),{0:0,1:1})",
    "rsolve(y(n)-y(n-1)/n,y(n))",
    "rsolve(y(n)-y(n-1)/n-1,y(n))",
    "rsolve((n-1)*y(n+2)-(n**2+3*n-2)*y(n+1)+2*n*(n+1)*y(n),y(n),{0:0,1:3})",
    "rsolve(y(n+1)-a*y(n),y(n),{1:a})",
    "rsolve_poly([-1,n+1],n**3,n,symbols=True)",
    # order-zero operators
    "rsolve_hyper([1],0,n)",
    "rsolve_hyper([1],0,n,symbols=True)",
    "rsolve_hyper([n],0,n)",
    "rsolve_hyper([1],n,n)",
    "rsolve_hyper([2],2**n,n)",
]


# SymPy's constants list follows set iteration here, so its order depends
# on the hash seed (`[C0, C1]` or `[C1, C0]`): compare it as a set.
SEED_ORDERED_CONSTANTS = {"rsolve_hyper([1,-2,1],0,n,symbols=True)"}


@pytest.mark.parametrize("source", CASES)
def test_live_structure(source):
    values = [eval(source, namespace(m)) for m in (sympy, sympy_bela)]
    if source in SEED_ORDERED_CONSTANTS:
        values = [(v[0], sorted(v[1], key=str)) for v in values]
    expected, actual = [structure(m, v) for m, v in zip((sympy, sympy_bela), values)]
    assert actual == expected


# Intentional dialect difference: docs/known-differences/rsolve-poly-returns-inconsistent-free-ansatz.md
@pytest.mark.parametrize(
    "source",
    [
        "rsolve_poly([-1,n+1],n**2,n)",
        "rsolve_poly([-1,n+1],n**2,n,symbols=True)",
    ],
)
def test_inconsistent_polynomial_dialect(source):
    assert eval(source, namespace(sympy_bela)) is None
    assert eval(source, namespace(sympy)) is not None


@pytest.mark.parametrize("order", [1, 2, 3, 4])
def test_generated_polynomial_exact_residual(order):
    rng = random.Random(774 + order)
    for degree in range(1, 5):
        outcomes = []
        for m in (sympy, sympy_bela):
            n = m.Symbol("n", integer=True)
            # Constant leading operator with nonzero sum has a unique
            # polynomial inverse; coefficients and target are independent.
            rng.seed(774 + order * 10 + degree)
            coefficients = [m.Integer(rng.randrange(1, 5)) for _ in range(order + 1)]
            polynomial = sum(rng.randrange(-4, 5) * n**j for j in range(degree + 1))
            rhs = m.expand(
                sum(c * polynomial.subs(n, n + i) for i, c in enumerate(coefficients))
            )
            sol = m.rsolve_poly(coefficients, rhs, n)
            assert (
                m.expand(
                    sum(c * sol.subs(n, n + i) for i, c in enumerate(coefficients))
                    - rhs
                )
                == 0
            )
            outcomes.append(structure(m, sol))
        assert outcomes[0] == outcomes[1]


@pytest.mark.parametrize(
    "source",
    [
        "rsolve(y(n+1)-y(n)**2,y(n))",
        "rsolve_hyper([-1,1],n*2**n+2**n,n)",
        "rsolve_poly([],0,n)",
        "rsolve_poly([0,0],0,n)",
        "rsolve_poly([1/n,1],0,n)",
        "rsolve(y(n+1)-sqrt(n)*y(n),y(n))",
        "rsolve(y(n+1)-y(n)-sin(n),y(n))",
        "rsolve(y(n+1)-y(a),y(n))",
        "rsolve(y(n+1)-y(n),y(n),{a:1})",
    ],
)
def test_live_errors(source):
    outcomes = []
    for m in (sympy, sympy_bela):
        try:
            eval(source, namespace(m))
        except (
            ValueError,
            AttributeError,
            TypeError,
            IndexError,
            m.PolynomialError,
        ) as exc:
            outcomes.append((type(exc).__name__, str(exc)))
        else:
            pytest.fail("expected an exception")
    assert outcomes[0] == outcomes[1]


@pytest.mark.parametrize(
    "source",
    [
        "y(n+2)-3*y(n+1)+2*y(n)",
        "y(n+1)-y(n)-n**2-1",
        "(n-1)*y(n+2)-(n**2+3*n-2)*y(n+1)+2*n*(n+1)*y(n)",
    ],
)
def test_public_residual_and_initial_values(source):
    for m in (sympy, sympy_bela):
        ns = namespace(m)
        n, y = ns["n"], ns["y"]
        equation = eval(source, ns)
        solution = m.rsolve(equation, y(n), {0: 2, 1: 3})
        substituted = equation
        applications = [t for t in m.preorder_traversal(equation) if t.func == y]
        for t in applications:
            substituted = substituted.subs(t, solution.subs(n, t.args[0]))
        assert m.simplify(substituted) == 0
        assert m.simplify(solution.subs(n, 0) - 2) == 0
        assert m.simplify(solution.subs(n, 1) - 3) == 0


def test_no_closed_form_does_not_return_zero_for_nonzero_initial_data():
    n = sympy_bela.Symbol("n", integer=True)
    f = sympy_bela.Function("f")
    recurrence = f(n + 2) - 2 * n * f(n + 1) + f(n)
    assert sympy_bela.rsolve(recurrence, f(n), {f(0): 1, f(1): 0}) is None


def test_indexed_binomial_initial_value():
    n = sympy_bela.Symbol("n", integer=True)
    y = sympy_bela.Function("y")
    recurrence = (-16 * n**2 + 32 * n - 12) * y(n - 1) + (4 * n**2 - 12 * n + 9) * y(n)
    solution = sympy_bela.rsolve(recurrence, y(n), {y(1): sympy_bela.binomial(2 * n + 1, 3)})
    assert solution is not None
    assert [solution.subs(n, k) for k in range(1, 5)] == [1, 12, 80, 448]
    residual = (-16 * n**2 + 32 * n - 12) * solution.subs(n, n - 1) + (
        4 * n**2 - 12 * n + 9
    ) * solution
    assert sympy_bela.simplify(residual.expand(func=True)) == 0


@pytest.mark.parametrize("polynomial", [False, True])
@settings(
    max_examples=12
    if settings.get_current_profile_name() == "gate"
    else settings.default.max_examples
)
@given(
    bias=st.integers(-3, 3),
    initial=st.integers(-5, 5),
    constant=st.integers(1, 4),
    multiplier=st.sampled_from([-2, -1, 1, 2, 3]),
)
def test_generated_public_solutions_satisfy_the_entire_equation(
    polynomial, bias, initial, constant, multiplier
):
    n = sympy_bela.Symbol("n", integer=True)
    f = sympy_bela.Function("f")
    # Positive leading weights never cause a forward step to divide by zero.
    # Choosing differences of weighted terms gives tractable cases, so the
    # property cannot pass vacuously by returning None for every input.
    slope = int(polynomial)
    a = slope * n + constant
    b = a + slope
    rhs = bias * (b - multiplier * a)

    def step(k, prev):
        lo = slope * k + constant
        hi = lo + slope
        return (multiplier * lo * prev + bias * (hi - multiplier * lo)) / hi

    terms = [Fraction(initial)]
    for k in range(6):
        terms.append(step(k, terms[-1]))
    second = terms[1]
    solution = sympy_bela.rsolve(
        b * f(n + 1) - multiplier * a * f(n) - rhs,
        f(n),
        {
            0: initial + n,
            f(1): sympy_bela.Rational(second.numerator, second.denominator) + 2 * (n - 1),
        },
    )
    assert solution is not None
    assert (
        sympy_bela.simplify(b * solution.subs(n, n + 1) - multiplier * a * solution - rhs)
        == 0
    )
    for k, term in enumerate(terms):
        assert solution.subs(n, k) == sympy_bela.Rational(term.numerator, term.denominator)


@pytest.mark.parametrize("offset", [1, 2, 4])
@pytest.mark.parametrize("scale", [1, 2, 3])
def test_generated_rational_and_hypergeometric(offset, scale):
    outcomes = []
    for m in (sympy, sympy_bela):
        n = m.Symbol("n", integer=True)
        q = scale * (n + offset) * (n + offset + 1)
        coefficients = [-q, q.subs(n, n + 1)]
        row = []
        for solver in (m.rsolve_ratio, m.rsolve_hyper):
            sol = solver(coefficients, 0, n)
            assert (
                m.simplify(
                    sum(a * sol.subs(n, n + i) for i, a in enumerate(coefficients))
                )
                == 0
            )
            row.append(structure(m, sol))
        outcomes.append(row)
    assert outcomes[0] == outcomes[1]


@pytest.mark.parametrize("base", [-2, 2, 3])
@pytest.mark.parametrize("degree", [0, 1, 2])
def test_generated_hypergeometric_particular(base, degree):
    outcomes = []
    for m in (sympy, sympy_bela):
        n = m.Symbol("n", integer=True)
        coefficients = [m.Integer(-1), m.Integer(1)]
        forcing = base**n * n**degree
        sol = m.rsolve_hyper(coefficients, forcing, n)
        assert m.simplify(sol.subs(n, n + 1) - sol - forcing) == 0
        outcomes.append(structure(m, sol))
    assert outcomes[0] == outcomes[1]


def test_public_exports_and_independent_constant_names():
    for m in (sympy, sympy_bela):
        ns = {name: getattr(m, name) for name in m.__all__}
        assert ns["rsolve"] is m.rsolve
        n = m.Symbol("n", integer=True)
        y = m.Function("y")
        first = m.rsolve(y(n + 1) - y(n), y(n))
        second = m.rsolve(y(n + 1) - 2 * y(n), y(n))
        assert first == m.Symbol("C0")
        assert second == m.Symbol("C0") * 2**n


def test_expand_callback_preserves_original_exception():
    for m in (sympy, sympy_bela):

        class CallbackFailure(Exception):
            pass

        original = CallbackFailure("recurrence expansion callback")

        class Bad(m.Expr):
            def _eval_expand_basic(self, _error=original, **hints):
                raise _error

        n = m.Symbol("n", integer=True)
        y = m.Function("y")
        with pytest.raises(CallbackFailure) as caught:
            m.rsolve(y(n + 1) - y(n) + Bad(), y(n))
        assert caught.value is original


@pytest.mark.parametrize("engine", [sympy, sympy_bela])
def test_expansion_callback_can_reenter_solver(engine):
    n = engine.Symbol("n", integer=True)
    y = engine.Function("y")

    class Fold(engine.Expr):
        def _eval_expand_basic(self, **hints):
            return engine.rsolve(y(n + 1) - y(n) - 1, y(n), {0: 0})

    solution = engine.rsolve(y(n + 1) - y(n) + Fold(), y(n), {0: 1})
    assert solution == 1 + n * (1 - n) / 2
