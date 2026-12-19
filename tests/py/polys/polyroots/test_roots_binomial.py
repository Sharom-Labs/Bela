"""Branch-safe factor-base roots: independent residual/completeness certificates."""

import pytest
import sympy
import sympy_bela.sympy as s
from sympy_bela.sympy.polys.polyroots import roots_binomial


def certify(polynomial, candidates, substitutions):
    """Check the ORIGINAL polynomial, not a flattened/reconstructed radicand."""
    n = polynomial.degree()
    assert len(candidates) == n
    coefficient = -polynomial.nth(0).subs(substitutions)
    specialized = [root.subs(substitutions) for root in candidates]
    if coefficient == 0:
        assert specialized == [0] * n
        return
    numeric = [complex(root.evalf(45)) for root in specialized]
    assert all(abs(a - b) > 1e-10 for i, a in enumerate(numeric) for b in numeric[:i])
    for root in specialized:
        residual = polynomial.as_expr().subs(substitutions).subs(polynomial.gen, root)
        assert abs(complex(residual.evalf(45))) < 1e-30


@pytest.mark.parametrize("n", [1, 2, 3, 4, 5, 6, 7, 8, 9])
@pytest.mark.parametrize("sign", [-1, 1])
def test_numeric_all_roots_order_and_precision(n, sign):
    t = s.Symbol("t")
    polynomial = s.Poly(t**n - sign * 16, t)
    candidates = roots_binomial(polynomial)
    certify(polynomial, candidates, {})
    values = [complex(root.evalf(30)) for root in candidates]
    key = lambda z: (abs(z.imag) > 1e-20, round(z.real, 12), round(z.imag, 12))
    assert values == sorted(values, key=key)
    floating = s.Poly(t**n + s.Float("1.25", 40), t)
    roots = roots_binomial(floating)
    certify(floating, roots, {})
    assert all(
        atom._prec >= s.Float("1.25", 40)._prec
        for root in roots
        for atom in root.atoms(s.Float)
    )


@pytest.mark.parametrize("n", [2, 3, 4, 5])
@pytest.mark.parametrize(
    "coefficient", [3 - s.pi, s.pi - 3, -1 - s.sqrt(2), s.sqrt(2) - 1]
)
def test_real_additive_coefficients_keep_all_roots_without_a_false_sort_claim(
    n, coefficient
):
    t = s.Symbol("t")
    polynomial = s.Poly(t**n - coefficient, t)
    # The coefficient sign need not exhaust the phase of an additive factor.
    # Four ordered zeta cases remain correct, but a complex seed rotates them.
    certify(polynomial, roots_binomial(polynomial), {})


@pytest.mark.parametrize(
    "assumptions", [{}, {"positive": True}, {"real": True}, {"nonzero": True}]
)
@pytest.mark.parametrize("n", [2, 3, 4, 5])
def test_perfect_power_products_and_quotients(n, assumptions):
    t, y = s.symbols("t y")
    x = s.Symbol("x", **assumptions)
    coefficient = (x**2 - 2 * x + 1) ** n * y ** (2 * n) / (x + y) ** n
    polynomial = s.Poly(t**n - coefficient, t)
    candidates = roots_binomial(polynomial)
    # The perfect power must actually be exposed, not left under a radical.
    assert all(
        not (power.base.has(x) and power.exp.is_Rational and power.exp.q > 1)
        for root in candidates
        for power in root.atoms(s.Pow)
    )
    points = [1, 2] if assumptions.get("positive") else [-2, -1, 1, 2]
    if (
        not assumptions.get("positive")
        and not assumptions.get("real")
        and not assumptions.get("nonzero")
    ):
        points += [s.I, -s.I]
    for value in points:
        certify(polynomial, candidates, {x: value, y: 3})


@pytest.mark.parametrize("n", [2, 3, 4, 5])
@pytest.mark.parametrize(
    "form",
    [
        "sqrt_square",
        "held_cube",
        "complex_power",
        "reciprocal_nested",
        "exponential",
        "quotient",
        "nested_product",
    ],
)
def test_nested_and_complex_powers_do_not_lose_their_branch(n, form):
    x, y, t = s.symbols("x y t")
    coefficients = {
        "sqrt_square": s.sqrt(x**2),
        "held_cube": s.Pow(x**3, s.Rational(2, 3), evaluate=False),
        "complex_power": s.Pow(x**2, s.I, evaluate=False),
        "reciprocal_nested": s.Pow(x**2, -s.S.Half, evaluate=False),
        "exponential": s.exp(s.I * x),
        "quotient": -((x + 1) ** 5) / x,
        "nested_product": s.sqrt(x**2 * y**2),
    }
    polynomial = s.Poly(t**n - coefficients[form], t)
    candidates = roots_binomial(polynomial)
    for value in [-2, -1, 1, 2, s.I, -s.I]:
        certify(polynomial, candidates, {x: value, y: 3})


@pytest.mark.parametrize("multiplicity", [-130, 130])
def test_wide_integer_factor_multiplicities_are_exact(multiplicity):
    x, y, t = s.symbols("x y t")
    coefficient = x ** (3 * multiplicity) / y**6
    polynomial = s.Poly(t**3 - coefficient, t)
    candidates = roots_binomial(polynomial)
    assert len(candidates) == 3
    assert candidates[0] == x**multiplicity / y**2
    for value in [-2, -1, s.I, -s.I]:
        specialized = [root.subs({x: value, y: 3}) for root in candidates]
        assert len(set(specialized)) == 3
        for root in specialized:
            assert s.expand(root**3 - coefficient.subs({x: value, y: 3})) == 0


def test_exact_sign_parity_forms_and_zero_multiplicity():
    t = s.Symbol("t")
    assert roots_binomial(s.Poly(t**3 - 8, t)) == [
        2,
        -1 - s.sqrt(3) * s.I,
        -1 + s.sqrt(3) * s.I,
    ]
    assert roots_binomial(s.Poly(t**3 + 8, t)) == [
        -2,
        1 - s.sqrt(3) * s.I,
        1 + s.sqrt(3) * s.I,
    ]
    assert roots_binomial(s.Poly(t**4 - 16, t)) == [-2, 2, -2 * s.I, 2 * s.I]
    assert roots_binomial(s.Poly(t**4 + 4, t)) == [-1 - s.I, -1 + s.I, 1 - s.I, 1 + s.I]
    for n in range(1, 9):
        assert roots_binomial(s.Poly(5 * t**n, t)) == [0] * n
        assert s.roots(s.Poly(5 * t**n, t)) == {s.S.Zero: n}


def test_malformed_and_nonfinite_policy_stays_114_not_master():
    def observe(module, source):
        import importlib

        formula = importlib.import_module(
            module.__name__ + ".polys.polyroots"
        ).roots_binomial
        t = module.Symbol("t")
        try:
            return repr(formula(eval(source, {**vars(module), "t": t})))
        except Exception as error:  # noqa: BLE001 - compare public errors
            return type(error).__name__, str(error)

    for source in [
        "Poly(0,t)",
        "Poly(5,t)",
        "Poly(t**3+nan,t)",
        "Poly(t**3+oo,t)",
        "Poly(t**2+t+1,t)",
    ]:
        assert observe(s, source) == observe(sympy, source)


def test_ninth_root_of_unity_neighbor_is_complete_and_not_wrong_math():
    x = s.Symbol("x")
    polynomial = s.Poly(x**6 + x**3 + 1, x)
    roots = s.roots(polynomial)
    assert len(roots) == sum(roots.values()) == 6
    certify(polynomial, list(roots), {})
    # (x**9-1)/(x**3-1): exactly the ninth roots with k not divisible by 3.
    expected = [
        complex(s.exp(2 * s.I * s.pi * k / 9).evalf(40)) for k in [1, 2, 4, 5, 7, 8]
    ]
    actual = [complex(root.evalf(40)) for root in roots]
    assert all(
        min(abs(value - phase) for phase in expected) < 1e-12 for value in actual
    )


def test_changed_control_zeros_and_lambert_assertions_have_independent_certificates():
    from sympy_bela.sympy import I, LambertW, Poly, S, exp, solve, sqrt, symbols
    from sympy_bela.sympy.physics.control.lti import TransferFunction

    a, x, p, signal, a0, a1 = symbols("a x p s a0 a1")
    expect4_ = TransferFunction(7 * p**3 + signal, p - signal, p)
    SP4 = TransferFunction(signal - a1 * p**3, a0 * signal + p, p)
    assert expect4_.zeros() == [
        -(7 ** (S(2) / 3)) * signal ** (S(1) / 3) / 7,
        7 ** (S(2) / 3) * signal ** (S(1) / 3) / 14
        - sqrt(3) * 7 ** (S(2) / 3) * I * signal ** (S(1) / 3) / 14,
        7 ** (S(2) / 3) * signal ** (S(1) / 3) / 14
        + sqrt(3) * 7 ** (S(2) / 3) * I * signal ** (S(1) / 3) / 14,
    ]
    assert SP4.zeros() == [
        signal ** (S(1) / 3) / a1 ** (S(1) / 3),
        -(signal ** (S(1) / 3)) / (2 * a1 ** (S(1) / 3))
        - sqrt(3) * I * signal ** (S(1) / 3) / (2 * a1 ** (S(1) / 3)),
        -(signal ** (S(1) / 3)) / (2 * a1 ** (S(1) / 3))
        + sqrt(3) * I * signal ** (S(1) / 3) / (2 * a1 ** (S(1) / 3)),
    ]
    for value in [-2, -1, 0, 1, 2, I, -I]:
        certify(Poly(expect4_.num, p), expect4_.zeros(), {signal: value})
        certify(Poly(SP4.num, p), SP4.zeros(), {signal: value, a1: 2})
    solutions = solve((a / x + exp(x / 2)).diff(x, 2), x)
    assert solutions == [
        6 * LambertW(-(a ** (S(1) / 3)) / 3),
        6 * LambertW(a ** (S(1) / 3) * (1 - sqrt(3) * I) / 6),
        6 * LambertW(a ** (S(1) / 3) * (1 + sqrt(3) * I) / 6),
    ]
    # x=6W(q) gives x**3*exp(x/2)=216*q**3=-8*a, using W*exp(W)=q.
    # This certifies each selected Lambert solution, not all infinitely many W branches.
    for solution in solutions:
        argument = next(iter(solution.atoms(LambertW))).args[0]
        assert s.expand(argument**3 + a / 27) == 0


def test_predicate_callback_error_identity_after_factor_base_collection():
    a, t = s.symbols("a t")
    marker = RuntimeError("root predicate failure")

    def predicate(root):
        raise marker

    with pytest.raises(RuntimeError) as caught:
        s.roots(s.Poly(t**3 - a, t), predicate=predicate)
    assert caught.value is marker


def test_pinned_master_flattening_has_a_concrete_nonzero_residual():
    # Do not adopt master's unsafe second flattening (#28189): it returns
    # x**(1/3) and its two root-of-unity multiples for t**3 - sqrt(x**2).
    # At x=-1 these all cube to -1, but sqrt(x²)=1. None is a root.
    x = s.Symbol("x")
    candidate = x ** s.Rational(1, 3)
    assert s.simplify((candidate**3 - s.sqrt(x**2)).subs(x, -1)) == -2
