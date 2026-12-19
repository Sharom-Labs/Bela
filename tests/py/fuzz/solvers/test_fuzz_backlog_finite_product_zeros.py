"""Finite factor roots must be validated against every original factor."""

import pytest
import sympy
import sympy_bela.sympy as sympy_bela


def equation(lib, case):
    x = lib.Symbol("x")
    p = lib.Symbol("p", positive=True)
    if case == "original-log-linear":
        return x, (p + x) * lib.log(x)
    if case == "original-log-rational":
        k = lib.Symbol("k", integer=True)
        r = lib.Symbol("r", real=True)
        return x, (k + 3 + r) * (x + lib.Rational(5, 6)) / x**4 * lib.log(
            x
        ) * lib.polygamma(0, 6)
    if case == "zero-is-pole":
        return x, x * lib.log(x)
    if case == "two-regular-zeros":
        return x, (x - 2) * lib.log(x)
    if case == "duplicate-zero":
        return x, (x - 1) * lib.log(x)
    if case == "log-zero-is-pole":
        return x, lib.log(x) / (x - 1)
    if case == "both-candidates-are-poles":
        return x, x * lib.log(x) / (x - 1)
    if case == "implicit-factor":
        return x, lib.Function("F")(x) * (x - 1)
    raise AssertionError(case)


@pytest.mark.parametrize(
    "case",
    [
        "original-log-linear",
        "original-log-rational",
        "zero-is-pole",
        "two-regular-zeros",
        "duplicate-zero",
        "log-zero-is-pole",
        "both-candidates-are-poles",
        "implicit-factor",
    ],
)
def test_product_zeros_match_complete_reference(case):
    def observe(lib):
        x, f = equation(lib, case)
        return lib.srepr(lib.solveset(f, x))

    assert observe(sympy_bela) == observe(sympy)


def test_log_finiteness_assumptions_are_not_weakened():
    # log(0) is infinite: do not obtain factorization by asserting that
    # log(x) is finite for every finite x, as SymPy's generic handler does.
    x = sympy_bela.Symbol("x", finite=True)
    assert sympy_bela.log(x).is_finite is None
    assert sympy_bela.srepr(sympy_bela.log(0)) == sympy.srepr(sympy.log(0)) == "zoo"
    assert sympy_bela.log(0).is_finite is False
    assert sympy_bela.solveset(sympy_bela.log(x) / x, x) == sympy_bela.FiniteSet(1)


@pytest.mark.parametrize("domain", ["real", "closed", "open", "finite"])
def test_finite_product_candidates_respect_requested_domain(domain):
    def observe(lib):
        x = lib.Symbol("x")
        domains = {
            "real": lib.S.Reals,
            "closed": lib.Interval(0, 1),
            "open": lib.Interval.open(0, 1),
            "finite": lib.FiniteSet(0, 1, 2),
        }
        return lib.srepr(lib.solveset((x - 2) * lib.log(x), x, domains[domain]))

    assert observe(sympy_bela) == observe(sympy)


def test_unknown_pole_membership_keeps_its_condition():
    def observe(lib):
        x, y = lib.symbols("x y")
        return lib.srepr(lib.solveset((x + y) / (x + 2), x))

    assert observe(sympy_bela) == observe(sympy)
