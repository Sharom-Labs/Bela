"""Exact master forms and independent integer arithmetic: #28744/#29769."""

import pytest
import sympy_bela.sympy as s

CASES = [
    ("Mod(3*Mod(x,7),7)", "Mod(3*x,7)"),
    ("Mod(5*Mod(x,3),3)", "Mod(2*x,3)"),
    ("Mod(2*Mod(x,3),5)", "Mod(2*Mod(x,3),5,evaluate=False)"),
    (
        "Mod(8*Mod(floor(x/64),4),64)",
        "8*Mod(Mod(floor(x/64),4),8,evaluate=False)",
    ),
    (
        "Mod(2*Mod(x,3)*Mod(y,4),5)",
        "Mod(2*Mod(x,3)*Mod(y,4),5,evaluate=False)",
    ),
    ("Mod(3*Mod(x,-7),-7)", "-Mod(4*x,7)"),
]


@pytest.mark.parametrize(("source", "expected"), CASES)
def test_exact_master_form(source, expected):
    x, y = s.symbols("x y", integer=True)
    ns = {"x": x, "y": y, "Mod": s.Mod, "floor": s.floor}
    # Explicit raw outer Mod nodes avoid letting the old buggy constructor
    # corrupt both sides of the comparison in the factor-duplication cases.
    assert eval(source, ns) == eval(expected, ns)


@pytest.mark.parametrize(
    ("multiplier", "modulus"), [(3, 7), (5, 3), (3, -7), (-5, 3), (-2, -5)]
)
def test_same_modulus_never_leaves_integer_multiplier_outside(multiplier, modulus):
    x = s.Symbol("x", integer=True)
    expr = s.Mod(multiplier * s.Mod(x, modulus), modulus)
    for point in range(-20, 21):
        assert expr.subs(x, point) == (multiplier * (point % modulus)) % modulus


def test_different_moduli_do_not_duplicate_factors():
    x, y = s.symbols("x y", integer=True)
    expr = s.Mod(2 * s.Mod(x, 3) * s.Mod(y, 4), 5)
    for a in range(-5, 6):
        for b in range(-5, 6):
            assert expr.subs({x: a, y: b}) == (2 * (a % 3) * (b % 4)) % 5


def test_original_floor_counterexample():
    x = s.Symbol("x", integer=True)
    expr = s.Mod(8 * s.Mod(s.floor(x / 64), 4), 64)
    for point in range(-512, 513, 32):
        assert expr.subs(x, point) == (8 * ((point // 64) % 4)) % 64
