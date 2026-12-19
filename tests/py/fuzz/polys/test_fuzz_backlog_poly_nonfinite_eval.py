"""A nonfinite polynomial substitution is not an asymptotic limit query."""

# Repository paths for directly executed tooling scripts.
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[4]))
sys.path.insert(0, str(Path(__file__).resolve().parents[4] / "just"))


import json

import pytest
import sympy as S
import sympy_bela.sympy as R

from just.fuzzing._fuzz_ops import outcome

CASES = json.loads(
    (Path(__file__).resolve().parent / "data/poly_eval_nonfinite.json").read_text()
)


@pytest.mark.parametrize("row", CASES, ids=lambda row: row["id"])
def test_original_and_actual_minimized_nonfinite_substitutions(row):
    assert outcome(row["case"], S) == row["reference"]
    assert outcome(row["case"], R) == row["reference"]


def observe(lib, shape, method, form, point, domain=None):
    x = lib.Symbol("x")
    expression = {
        "zero": lib.Integer(0),
        "constant": lib.Integer(1),
        "linear": x,
        "monomial": x**2,
        "positive": x**2 + 2 * x + 3,
        "mixed": -3 * x**3 + x**2 - x,
    }[form]
    kwargs = {} if domain is None else {"domain": getattr(lib, domain)}
    poly = getattr(lib, shape)(expression, x, **kwargs)
    a = {
        "oo": lib.oo,
        "-oo": -lib.oo,
        "zoo": lib.zoo,
        "nan": lib.nan,
        "integer": lib.Integer(-2),
        "rational": lib.Rational(7, 3),
        "complex": lib.I,
        "float": lib.Float("1.5"),
    }[point]
    value = poly.eval(a) if method == "eval" else poly.subs(x, a)
    return lib.srepr(value)


@pytest.mark.parametrize("shape", ["Poly", "PurePoly"])
@pytest.mark.parametrize("method", ["eval", "subs"])
@pytest.mark.parametrize(
    "form", ["zero", "constant", "linear", "monomial", "positive", "mixed"]
)
@pytest.mark.parametrize("point", ["oo", "-oo", "zoo", "nan"])
def test_numeric_domain_nonfinite_points_keep_literal_protocol(
    shape, method, form, point
):
    assert observe(R, shape, method, form, point) == observe(
        S, shape, method, form, point
    )


@pytest.mark.parametrize("shape", ["Poly", "PurePoly"])
@pytest.mark.parametrize("method", ["eval", "subs"])
@pytest.mark.parametrize("point", ["integer", "rational", "complex", "float"])
def test_finite_horner_evaluation_is_unchanged(shape, method, point):
    assert observe(R, shape, method, "mixed", point) == observe(
        S, shape, method, "mixed", point
    )


@pytest.mark.parametrize("shape", ["Poly", "PurePoly"])
@pytest.mark.parametrize("point", ["oo", "-oo", "zoo", "nan"])
def test_explicit_expression_domain_keeps_its_own_arithmetic(shape, point):
    assert observe(R, shape, "eval", "mixed", point, "EX") == observe(
        S, shape, "eval", "mixed", point, "EX"
    )


@pytest.mark.parametrize("domain", ["EX", "EXRAW"])
@pytest.mark.parametrize("point", ["oo", "-oo", "zoo", "nan"])
def test_expression_domain_zero_absorption_is_not_changed(domain, point):
    def result(lib):
        k = getattr(lib, domain)
        value = {"oo": lib.oo, "-oo": -lib.oo, "zoo": lib.zoo, "nan": lib.nan}[point]
        zero, a = k.from_sympy(lib.Integer(0)), k.from_sympy(value)
        forward = lib.srepr(k.to_sympy(zero * a))
        assert forward == lib.srepr(k.to_sympy(a * zero))
        return forward

    assert result(R) == result(S) == ("Integer(0)" if domain == "EX" else "nan")


def test_literal_substitution_does_not_replace_the_limit_algorithm():
    for lib in (S, R):
        x = lib.Symbol("x")
        expression = -3 * x**3 + x**2 - x
        assert lib.limit(expression, x, lib.oo) == -lib.oo
        assert lib.srepr(lib.Poly(expression, x).subs(x, lib.oo)) == "nan"
