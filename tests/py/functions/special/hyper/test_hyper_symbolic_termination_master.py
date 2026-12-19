"""#30716: safe symbolic termination, including Sum's convergence driver."""

import pytest
import sympy
import sympy_bela.sympy as s


def test_original_hyper_radius_and_unknown_denominator_control():
    n = s.Symbol("n", positive=True, integer=True)
    m = s.Symbol("m", integer=True)
    z = s.Symbol("z")
    assert s.hyper((1 - n,), [], z).radius_of_convergence is s.oo
    assert s.hyper((1 - n,), [], z).convergence_statement is s.true
    # Do not feed symbolic lower poles into literal cancellation comparisons.
    assert s.hyper((1, 1 - n), (-m,), z).radius_of_convergence == 1
    oldn = sympy.Symbol("n", positive=True, integer=True)
    oldz = sympy.Symbol("z")
    assert sympy.hyper((1 - oldn,), [], oldz).radius_of_convergence == 1


def test_complete_original_finite_binomial_mean():
    n, k = s.symbols("n k", positive=True, integer=True)
    p = s.Symbol("p", positive=True)
    distribution = s.binomial(n, k) * p**k * (1 - p) ** (n - k)
    res = s.Sum(distribution * k, (k, 0, n)).doit().simplify()
    assert res == n * p
    assert res.simplify().count_ops() <= res.count_ops() + 2
    # The binomial theorem differentiated in p proves the mean n*p;
    # finite exact specializations independently exercise the original sum.
    for count in range(1, 7):
        for probability in (s.Rational(1, 5), s.Rational(4, 3), s.S.One):
            direct = sum(
                j
                * s.binomial(count, j)
                * probability**j
                * (1 - probability) ** (count - j)
                for j in range(count + 1)
            )
            assert direct == count * probability


@pytest.mark.parametrize("upper", ["1-n", "-n", "-n-1", "0"])
@pytest.mark.parametrize("lower", ["[]", "[1]", "[Rational(1,2)]", "[b]", "[I]", "[q]"])
def test_provably_regular_lower_parameters_give_polynomial(upper, lower):
    n = s.Symbol("n", positive=True, integer=True)
    b = s.Symbol("b", positive=True)
    q = s.Symbol("q", integer=False)
    z = s.Symbol("z")
    ns = {"n": n, "b": b, "q": q, "Rational": s.Rational, "I": s.I}
    h = s.hyper((eval(upper, ns),), eval(lower, ns), z)
    assert h.radius_of_convergence is s.oo
    assert h.convergence_statement is s.true


def test_unknown_or_potentially_singular_lower_parameters_keep_legacy_results():
    for assumptions in ({}, {"integer": True}, {"nonpositive": True}):
        n = s.Symbol("n", integer=True, positive=True)
        b = s.Symbol("b", **assumptions)
        z = s.Symbol("z")
        oldn = sympy.Symbol("n", integer=True, positive=True)
        oldb = sympy.Symbol("b", **assumptions)
        oldz = sympy.Symbol("z")
        assert str(s.hyper((1 - n,), (b,), z).radius_of_convergence) == str(
            sympy.hyper((1 - oldn,), (oldb,), oldz).radius_of_convergence
        )
