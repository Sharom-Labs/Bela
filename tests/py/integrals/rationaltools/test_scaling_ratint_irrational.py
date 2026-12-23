"""Rational integration with irrational and complex residues.

`log_to_real` counts the real roots of `c(r_u, v)` for every real root
`r_u` of its resultant. When `r_u` is irrational the polynomial is over EX,
where SymPy builds the whole Sturm sequence (every zero test of an
algebraic coefficient may compute a minimal polynomial) before
`dup_sign_variations` rejects the domain; bela rejects it first. The sign
probes of `Expr._eval_is_extended_positive_negative` are memoized per
number (both polarities from one evaluation), `roots(..., filter='R')` in
`_get_real_roots` skips rational factors without real roots, and
`factor_list` over ZZ/QQ finds the linear factors of square-free
polynomials of degree 8 or more by p-adic Newton lifting before
Zassenhaus.

Pinned SymPy 1.14 results: fuzz-case integrals, EX root-count errors, and
factorizations with many linear factors. Use --reference-mode=live to check
the snapshot against SymPy explicitly.
"""

import json
import random
import re
from pathlib import Path

import pytest
import sympy_bela.sympy as sympy_bela
from integral_answers import assert_same_or_as_good

REFERENCE = json.loads(
    (Path(__file__).parent / "data/scaling_irrational_sympy_1_14.json").read_text(
        encoding="utf-8"
    )
)


def check_reference(request, expected, run, *args):
    if request.config.getoption("--reference-mode") != "cached":
        import sympy

        assert sympy.__version__ == REFERENCE["sympy"]
        assert run(sympy, *args) == expected
    assert run(sympy_bela, *args) == expected


def expected_integral(src):
    value = REFERENCE["integrals"][src]
    return tuple(value) if isinstance(value, list) else value


# SymPy 1.14 integrates each in under ~1 s.
LIVE = [
    "(x**2 - x + 2)/((2*x - 3)*(x**3 - x**2 + 3*x - 3))",
    "1/((x - 2)*(x**3 + 2*x**2 - 2*x - 1))",
    "-3*x/((2*x - 2)*(3*x - 3)*(x**2 + 3)*(x**2 - x - 1))",
    "(-3*x - 3)/((x**2 + x - 2)*(x**2 + 2*x + 1)*(x**4 + 2*x**2 + 4))",
    "-1/(x**4 - x**2 + 4)",
    "(x - 2)/(x**4 + 4)",
    "(-3*x**2 - 2*x)/((x - 3)*(x - 2)*(2*x - 5)*(x**2 + 2*x + 1)*(x**2 + 3*x + 3))",
    "(3*x**2 - 3*x + 3)/((x**3 + x**2 - 1)*(x**3 - 2*x**2 - 3*x - 2))",
    "(3*x**2 - 3*x - 3)/((x**2 - 2*x - 1)*(x**2 - x + 2))",
    "1/((x - 2)*(3*x - 1)*(x**2 - 3*x + 1))",
]


def run(M, src):
    x = M.Symbol("x")
    try:
        out = M.srepr(M.integrate(eval(src, {"x": x}), x))
    except Exception as e:  # noqa: BLE001 - compare the error
        return ("error", type(e).__name__, str(e))
    # RootSum dummies: number them in order of appearance.
    seen = {}
    return re.sub(
        r"dummy_index=\d+",
        lambda m: f"dummy_index={seen.setdefault(m.group(0), len(seen))}",
        out,
    )


@pytest.mark.parametrize("src", LIVE)
def test_same_as_sympy(src, request):
    expected = expected_integral(src)
    if request.config.getoption("--reference-mode") != "cached":
        import sympy

        assert sympy.__version__ == REFERENCE["sympy"]
        assert run(sympy, src) == expected
    actual = run(sympy_bela, src)
    if isinstance(actual, tuple) or isinstance(expected, tuple):
        assert actual == expected
        return
    x = sympy_bela.Symbol("x")
    assert_same_or_as_good(eval(src, {"x": x}), x, actual, expected)


@pytest.mark.parametrize(
    "src",
    [
        "x**3 + sqrt(2)*x + 1",
        "x**4 - sqrt(3)*x**2 + 1",
        "x**5 - sqrt(2)*x**3 + (1 + sqrt(3))*x - 2",
        "(x**2 - sqrt(2))*(x**3 + x + sqrt(5))",
    ],
)
def test_count_roots_over_ex_is_a_domain_error(src, request):
    def count(M, src):
        x = M.Symbol("x")
        p = M.Poly(eval(src, {"x": x, "sqrt": M.sqrt}), x)
        try:
            return p.domain.__class__.__name__, p.count_roots()
        except Exception as e:  # noqa: BLE001 - compare the error
            return ("error", type(e).__name__, str(e))

    expected = tuple(REFERENCE["errors"][src])
    assert expected[0] == "error"
    check_reference(request, expected, count, src)


def _linear_factor_cases():
    rng = random.Random(20261103)
    cases = []
    for _ in range(40):
        parts = [
            f"({rng.randint(1, 40)}*x + ({rng.randint(-60, 60)}))**{rng.choice([1, 1, 1, 2, 3])}"
            for _ in range(rng.randint(3, 24))
        ]
        for _ in range(rng.randint(0, 3)):
            d = rng.randint(2, 6)
            cs = " + ".join(f"({rng.randint(-9, 9)})*x**{k}" for k in range(d))
            parts.append(f"({cs} + {rng.randint(1, 5)}*x**{d})")
        if rng.random() < 0.3:
            parts.append(f"({rng.randint(-5, 5)})")
        cases.append(("*".join(parts), rng.choice([None, "QQ"])))
    cases.append(("prod(7*x - i for i in range(1, 70))", None))
    cases.append(("prod(x - i for i in range(-30, 31))*(x**4 + 1)", None))
    return cases


def run_factor(M, src, dom):
    x = M.Symbol("x")
    e = M.expand(eval(src, {"x": x, "prod": M.prod}))
    p = M.Poly(e, x, domain=dom) if dom else M.Poly(e, x)
    return M.srepr(p.factor_list())


@pytest.mark.parametrize("src, dom", _linear_factor_cases())
def test_linear_factors_same_as_sympy(src, dom, request):
    check_reference(request, REFERENCE["factors"][src], run_factor, src, dom)
