"""Integer image canonicalization must not invent missing wildcard bindings."""

import json
import re
from pathlib import Path

import pytest
import sympy
import sympy_bela.sympy as sympy_bela
from module_namespace import public
from support.references.nonfinite_equation_reference import (
    no_finite_zero,
    reference_nonfinite_equation,
)
from verified_sympy_bugs import corrected

NONFINITE_INVERSES = {
    row["source"]: row
    for row in json.loads(
        (
            Path(__file__).parents[1]
            / "fuzz/solvers/data/solveset_nonfinite_addends.json"
        ).read_text()
    )["inverses"]
}


@pytest.mark.parametrize(
    "source",
    [
        "nan",
        "oo",
        "-oo",
        "zoo",
        "I*oo",
        "2*n+nan",
        "2*n+oo",
        "2*n+zoo",
        "n",
        "-n",
        "2*n",
        "2*n+1",
        "-2*n+1",
        "2*n+Rational(1,2)",
        'Float("1.25")*n+1',
        '2*n+Float("1.25")',
        "Integer(2)",
        "sin(n)",
        "Abs(n)",
    ],
)
@pytest.mark.parametrize("domain", ["S.Integers", "S.Naturals", "FiniteSet(0,1)"])
def test_integer_image_affine_match(source, domain):
    def run(module):
        ns = public(module)
        ns["n"] = module.Symbol("n", integer=True)
        try:
            lam = module.Lambda(ns["n"], eval(source, ns))
            result = module.imageset(lam, eval(domain, ns))
            return "ok", module.srepr(result)
        except Exception as error:  # noqa: BLE001 - compare the error
            return "err", type(error).__name__, str(error)

    actual, expected = run(sympy_bela), run(sympy)
    if (source, domain) == ("Integer(2)", "S.Naturals"):
        # SymPy builds a Range with the step 0; the image is one point.
        assert expected[0] == "err"
        expected = ("ok", "FiniteSet(Integer(2))")
    assert actual == expected, (source, domain)


@pytest.mark.parametrize(
    "source",
    [
        "csc(exp(x))",
        "sec(exp(x))",
        "acoth(exp(x))",
        "acsc(exp(x))",
        "exp(x)+elliptic_k(1)",
        "exp(x)+oo",
        "exp(x)-oo",
        "exp(x)+zoo",
        "csc(x)",
        "sec(x)",
        "acoth(x)",
        "acsc(x)",
        "exp(x)+1",
        "exp(x)-1",
    ],
)
def test_exponential_inverse_image_match(source):
    def run(module):
        ns = public(module)
        ns["x"] = module.Symbol("x")
        try:
            result = module.solveset(eval(source, ns), ns["x"])
            return "ok", re.sub(
                r"dummy_index=-?\d+", "dummy_index=N", module.srepr(result)
            )
        except Exception as error:  # noqa: BLE001 - compare the error
            return "err", type(error).__name__, str(error)

    expected = run(sympy)
    if source in NONFINITE_INVERSES:
        row = NONFINITE_INVERSES[source]
        assert expected == tuple(row["old"])
        ns = public(sympy)
        x = ns["x"] = sympy.Symbol("x")
        expression = eval(source, ns)
        assert no_finite_zero(expression, sympy.S.Complexes)
        dummy_expression = expression.xreplace({x: sympy.Dummy("C", complex=True)})
        assert row["hits"] == [
            re.sub(r"dummy_index=-?\d+", "dummy_index=N", sympy.srepr(dummy_expression))
        ]
        sympy.core.cache.clear_cache()
        with reference_nonfinite_equation() as hits:
            reviewed = run(sympy)
        assert hits == row["hits"]
        assert reviewed == tuple(row["expected"]) == ("ok", "EmptySet")
        assert reviewed == corrected(("solveset.nonfinite-inverse", source), expected)
        sympy.core.cache.clear_cache()
        assert run(sympy) == expected
        expected = reviewed
    if source in ("csc(x)", "sec(x)"):
        # Neither reciprocal trigonometric function can be zero at a valid
        # complex point. 1.14 and pinned master instead retain undefined nan;
        # preserve that exact baseline and require the certified empty set.
        assert expected == ("ok", "FiniteSet(nan)"), source
        expected = ("ok", "EmptySet")
    if source in ("csc(exp(x))", "sec(exp(x))", "acoth(exp(x))", "acsc(exp(x))"):
        # None of these functions is zero at a finite argument; SymPy fails
        # inside its matcher.
        assert expected[:2] == ("err", "KeyError"), source
        expected = ("ok", "EmptySet")
    assert run(sympy_bela) == expected, source
