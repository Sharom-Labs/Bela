"""Rational integration with many linear factors: `_get_real_roots` takes
rational roots whose multiplicities add up to the degree as all the real
roots (Sturm sequences over QQ explode on `log_to_real`'s resultants),
Zassenhaus accepts a lifted factor combination by exact division (rather
than multiplying out the complementary factors for the Mignotte test), and
resultants over ZZ[u] are multimodular.

The fixed-seed rational, factorization and root-count witnesses retain
exact SymPy 1.14.0 answers. The three many-linear-factor answers were
captured from the closed form (residues at -i of x**2/prod(x+j)).
"""

import json
import random
from pathlib import Path

import pytest
import sympy_bela.sympy as sympy_bela
from integral_answers import assert_same_or_as_good

REFERENCE = json.loads(
    Path(__file__)
    .with_name("scaling_ratint_sympy_1_14.json")
    .read_text(encoding="utf-8")
)


def _cases():
    rng = random.Random(20261101)
    cases = []
    for _ in range(30):
        facs = []
        for _ in range(rng.randint(2, 4)):
            kind = rng.random()
            if kind < 0.6:
                facs.append(f"({rng.randint(1, 3)}*x + ({rng.randint(-6, 6)}))")
            elif kind < 0.85:
                facs.append(f"(x**2 + ({rng.randint(1, 5)}))")
            else:
                facs.append(
                    f"(x**2 + ({rng.randint(-3, 3)})*x + ({rng.randint(-4, 4)}))"
                )
        num = f"({rng.randint(-3, 3)})*x**{rng.randint(0, 3)} + ({rng.randint(1, 4)})"
        cases.append(f"({num})/({'*'.join(facs)})")
    cases += [
        "x**2/prod(x + i for i in range(1, 5))",
        "x**2/prod(x + i for i in range(1, 7))",
        "1/prod(2*x + i for i in range(1, 6))",
        "(x**3 + 1)/prod(x - i for i in range(1, 6))",
    ]
    return cases


def run(src):
    x = sympy_bela.Symbol("x")
    try:
        return sympy_bela.srepr(
            sympy_bela.integrate(eval(src, {"x": x, "prod": sympy_bela.prod}), x)
        )
    except Exception as e:  # noqa: BLE001 - compare the error
        return ("error", type(e).__name__, str(e))


@pytest.mark.parametrize("src", _cases())
def test_same_as_sympy(src):
    want = REFERENCE["integrals"][src]
    want = tuple(want) if isinstance(want, list) else want
    got = run(src)
    if isinstance(want, tuple) or isinstance(got, tuple):
        assert got == want
        return
    x = sympy_bela.Symbol("x")
    integrand = eval(src, {"x": x, "prod": sympy_bela.prod})
    assert_same_or_as_good(integrand, x, got, want)


# Keep a degree-eight regression in the gate; the larger cases deliberately
# exercise scaling of the full partial-fraction integral and take >100 ms.
@pytest.mark.parametrize(
    "n",
    [
        8,
        pytest.param(10, marks=pytest.mark.slow),
        pytest.param(12, marks=pytest.mark.slow),
    ],
)
def test_many_linear_factors(n):
    x = sympy_bela.Symbol("x")
    got = sympy_bela.integrate(
        x**2 / sympy_bela.prod([x + i for i in range(1, n + 1)]), x
    )
    assert sympy_bela.srepr(got) == REFERENCE["many_linear_factors"][str(n)]


def _factor_cases():
    rng = random.Random(20261102)
    cases = []
    for _ in range(30):
        parts = []
        for _ in range(rng.randint(1, 14)):
            d = rng.choice([1, 1, 1, 2, 2, 3, 4])
            cs = [rng.randint(-9, 9) for _ in range(d + 1)]
            cs[0] = cs[0] or rng.choice([1, 2, 3, -1])
            parts.append(
                "("
                + "+".join(f"({c})*x**{len(cs) - 1 - i}" for i, c in enumerate(cs))
                + ")"
            )
        src = "*".join(parts)
        if rng.random() < 0.3:
            src = f"({src}) + {rng.randint(-5, 5)}"
        cases.append(src)
    cases.append("prod(x - i for i in range(1, 41))")
    cases.append("prod(3*x - 2*i + 1 for i in range(1, 25))*(x**2 + 1)")
    return cases


@pytest.mark.parametrize("src", _factor_cases())
def test_zassenhaus_same_as_sympy(src):
    x = sympy_bela.Symbol("x")
    e = sympy_bela.expand(eval(src, {"x": x, "prod": sympy_bela.prod}))
    assert sympy_bela.srepr(sympy_bela.factor_list(e)) == REFERENCE["factor_lists"][src]


def _sqf_case(seed):
    rng = random.Random(seed)
    parts, deg = [], 0
    while deg < rng.randint(48, 56):
        d = rng.choice([1, 1, 2, 3])
        cs = [rng.randint(-30, 30) for _ in range(d + 1)]
        cs[0] = cs[0] or 1
        e = rng.choice([1, 1, 2, 3])
        terms = "+".join(f"({c})*x**{len(cs) - 1 - i}" for i, c in enumerate(cs))
        parts.append(f"({terms})**{e}")
        deg += d * e
    sign = "-" if rng.random() < 0.3 else ""
    return f"{sign}{rng.randint(1, 6)}*" + "*".join(parts)


@pytest.mark.parametrize("seed", range(20261101, 20261104))
def test_sqf_and_root_counts_same_as_sympy(seed):
    # The multimodular gcd of dup_sqf_part (degree > 47) and the integer
    # Sturm sequences of count_roots.
    src = _sqf_case(seed)
    x = sympy_bela.Symbol("x")
    e = sympy_bela.expand(eval(src, {"x": x}))
    p = sympy_bela.Poly(e, x)
    got = (
        sympy_bela.srepr(sympy_bela.sqf_part(e)),
        sympy_bela.srepr(sympy_bela.sqf_list(e)),
        p.count_roots(),
        p.count_roots(-3, 2),
        p.count_roots(sympy_bela.Rational(-7, 3), 5),
    )
    assert got == tuple(REFERENCE["sqf_root_counts"][src])
