"""Seeded sparse factor/GCD checks against SymPy 1.14, with exact forms."""

import random
from itertools import pairwise

import pytest
import sympy
import sympy_bela.sympy as sympy_bela


def run(module, source):
    if module is sympy:
        sympy.core.random.seed(0)
    namespace = {
        name: getattr(module, name)
        for name in (
            "symbols",
            "factor",
            "factor_list",
            "gcd",
            "expand",
            "prod",
            "Rational",
            "Float",
            "Poly",
        )
    }
    namespace["v"] = module.symbols("v0:16")
    return module.srepr(eval(source, namespace))


def check(source):
    assert run(sympy_bela, source) == run(sympy, source), source


def sparse_factor_sources():
    rng = random.Random(0xFA_C704)
    for _ in range(55):
        n = rng.randrange(3, 7)
        order = list(range(n))
        rng.shuffle(order)
        factors = []
        for i, j in pairwise(order):
            a, b = rng.choice([-3, -2, 1, 2]), rng.choice([-2, 1, 3])
            factors.append(f"({a}*v[{i}]+{b}*v[{j}]+{rng.randrange(-3, 4)})")
        yield f"factor(expand(Rational(-6,5)*{'*'.join(factors)}))"


def sparse_gcd_sources():
    rng = random.Random(0x6CD_004)
    for case in range(80):
        n = rng.randrange(3, 9)
        h = (
            "+".join(
                f"({rng.randrange(-4, 5)})*v[{i}]*v[{(i + 1) % n}]" for i in range(n)
            )
            + "+1"
        )
        a = "+".join(f"({rng.randrange(-3, 4)})*v[{i}]" for i in range(1, n))
        b = "+".join(f"({rng.randrange(-3, 4)})*v[{i}]" for i in range(2, n))
        # Independent leading variables ensure the affine cofactors are coprime.
        a, b = f"(v[0]+{a}+2)", f"(v[1]+{b}-3)"
        scalar = "Rational(-6,5)" if case % 2 else "-6"
        yield f"gcd(expand({scalar}*({h})*{a}), expand(9*({h})*{b}))"


@pytest.mark.parametrize(
    "source",
    [
        # Factors vanish/become constants/coincide on the first trial line.
        "gcd(expand(((v[1]-4*v[0])**2+1)*(v[1]-4*v[0])), expand(((v[1]-4*v[0])**2+1)*(v[2]+1)))",
        "gcd(expand((v[0]*v[1]+v[2]+1)*(v[1]-4*v[0]+1)), expand((v[0]*v[1]+v[2]+1)*(v[0]+1)))",
        # No affine cofactor: must retain the ordinary fallback.
        "gcd(expand((v[0]+v[1]+v[2])*(v[0]**2+v[1]+1)), expand((v[0]+v[1]+v[2])*(v[1]**2+v[2]+1)))",
        "gcd(expand(6*(v[0]**2+v[1]**2+v[2]**2)*(v[0]**2+1)), expand(-9*(v[0]**2+v[1]**2+v[2]**2)*(v[1]**2+1)))",
        "gcd(0, -(v[0]+v[1]+v[2]))",
        # Degree-one variable last; repeated nonlinear coefficient content.
        "factor(expand((v[0]**2+v[1]**2+1)**2*(v[2]+v[0]**2+v[1])))",
        "factor(expand((2*v[0]+3*v[1])*(v[1]+v[2])**3))",
        "factor(expand((v[0]+1)*(v[1]+v[2]+1)), v[0], v[1], v[2], domain='QQ')",
        "factor(expand((v[0]+1)*(v[1]+v[2]+1)/5))",
        "factor((v[0]**2-v[1]**2)/(v[0]+v[1]))",
        "factor(expand((v[0]+Float(1.5))*(v[1]+1)))",
        "factor(expand((v[0]+v[1])*(v[2]+1)), deep=True)",
        "factor(expand((v[0]+v[1])*(v[2]+1)), fraction=False)",
        "factor(v[0]**1000*v[1]+v[0]**1000*v[2])",
    ],
)
def test_sparse_adversarial_and_fallback(source):
    check(source)


def test_sparse_gcd_24_variables_exact_result():
    # SymPy's own 24-variable dense heuristic can time out; the exact gcd
    # follows from the two independent affine cofactors, not a weak identity.
    v = sympy_bela.symbols("w0:24")
    h = sum(v[i] * v[(i + 1) % 24] for i in range(24)) + 1
    f = sympy_bela.expand(h * (sum(v) + 2))
    g = sympy_bela.expand(h * (v[0] - v[-1] + 3))
    assert sympy_bela.srepr(sympy_bela.gcd(f, g)) == sympy_bela.srepr(h)


def test_factor_noncommutative_fallback():
    for module in (sympy, sympy_bela):
        x, y = module.symbols("x y", commutative=False)
        result = module.srepr(module.factor(x * y + x))
        if module is sympy:
            expected = result
        else:
            assert result == expected


def batches(sources):
    cases = list(sources)
    return [
        pytest.param(cases[i : i + 16], id=f"{i:02}") for i in range(0, len(cases), 16)
    ]


def check_grid(sources, stored):
    expected = stored(
        "srepr of the fixed sparse factor/gcd expressions (16 named generators)",
        {"sources": sources, "reference_random_seed": 0},
        lambda: [run(sympy, source) for source in sources],
    )
    for source, answer in zip(sources, expected, strict=True):
        assert run(sympy_bela, source) == answer, source


@pytest.mark.parametrize("sources", batches(sparse_factor_sources()))
def test_seeded_sparse_factor_content(sources, stored_sympy_reference):
    check_grid(sources, stored_sympy_reference)


@pytest.mark.parametrize("sources", batches(sparse_gcd_sources()))
def test_seeded_sparse_affine_gcd(sources, stored_sympy_reference):
    check_grid(sources, stored_sympy_reference)
