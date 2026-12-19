"""A fast-path polynomial candidate still has to belong to the target domain."""

import pytest
import sympy
import sympy_bela.sympy as sympy_bela


@pytest.mark.parametrize("domain", [sympy_bela.S.Complexes, sympy_bela.S.Reals])
@pytest.mark.parametrize("case", ["quadratic", "product", "rational"])
def test_nonfinite_coefficient_candidates_do_not_escape_the_finite_domain(case, domain):
    x = sympy_bela.Symbol("x")
    a = sympy_bela.I * sympy_bela.oo
    expressions = {
        "quadratic": x**2 + a,
        "product": x * (x + a),
        "rational": x + a + 1 / x,
    }
    assert sympy_bela.solveset(expressions[case], x, domain) == sympy_bela.S.EmptySet
    assert domain.contains(sympy_bela.nan) is sympy_bela.S.false


def test_independent_leading_coefficient_and_pole_certificate():
    # Write the infinite coefficient as I/u, u -> 0+. Clearing its
    # denominator gives these exact polynomials. At u=0 the quadratic
    # has no finite root; the other two can only suggest x=0, where the
    # ORIGINAL equations are undefined. No finite point survives.
    for module in [sympy, sympy_bela]:
        x = module.Symbol("x")
        a = module.I * module.oo
        for original in [x * (x + a), x + a + 1 / x]:
            assert original.subs(x, 0) != 0


@pytest.mark.parametrize("module", [sympy, sympy_bela])
def test_finite_roots_and_explicit_domain_restrictions_remain_unchanged(module):
    x = module.Symbol("x")
    assert module.solveset(x**2 - 1, x, module.Interval(0, 2)) == module.FiniteSet(1)
    assert module.solveset(x**2 + 1, x, module.S.Complexes) == module.FiniteSet(
        -module.I, module.I
    )
    assert module.solveset(x**2 + 1, x, module.S.Reals) == module.S.EmptySet
