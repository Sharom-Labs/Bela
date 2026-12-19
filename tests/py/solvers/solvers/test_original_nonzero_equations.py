"""Original nonzero proofs must survive solver real/imaginary preprocessing."""

import pytest
import sympy
import sympy_bela.sympy as s
from support.adoptions.original_nonzero_adoptions import DATA


@pytest.mark.parametrize("row", DATA["nonzero_cases"], ids=lambda row: row["key"][1])
def test_exponential_original_equations_have_no_roots(row):
    source = row["key"][1]
    x = s.Symbol("x")
    assert eval(source, {**vars(s), "x": x}) == []
    # Independent analytic certificate: exp(z)*exp(-z)=1 on C. The original
    # arguments are finite when x!=0, so neither equation has a zero; x=0 is
    # outside their domain, not an exceptional root.
    for part in (s.re, s.im):
        argument = part(x) / x
        assert s.exp(argument) * s.exp(-argument) == 1


def test_positive_max_original_has_no_zero():
    x = s.Symbol("x")
    assert s.solve(s.Max(x, s.cos(1)), x) == []


@pytest.mark.parametrize("check", [True, False])
def test_explicit_unchecked_assumption_contract(check):
    p = s.Symbol("p", positive=True)
    assert s.solve(p, p, check=check) == ([] if check else [0])


@pytest.mark.parametrize(
    "source",
    ["solve(exp(x)-1,x)", "solve(x**2-1,x)", "solve(cosh(x),x)"],
)
def test_potentially_zero_expressions_keep_their_solver(source, sympy_reference):
    expected = sympy_reference.expected_value(
        ("nonzero_solver_controls", source),
        lambda: sympy.srepr(eval(source, {**vars(sympy), "x": sympy.Symbol("x")})),
    )
    assert s.srepr(eval(source, {**vars(s), "x": s.Symbol("x")})) == expected
