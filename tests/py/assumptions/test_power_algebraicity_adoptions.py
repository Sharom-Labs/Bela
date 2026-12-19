"""PRs #30523/#30667: zero/infinite powers must have consistent facts."""

import pytest
import sympy_bela.sympy as s


@pytest.mark.parametrize(
    ("source", "expected"),
    [
        ("Pow(0, e, evaluate=False)", None),
        ("Pow(0, -1, evaluate=False)", False),
        ("Pow(0, -S.Half, evaluate=False)", False),
        ("Pow(0, -oo, evaluate=False)", False),
        ("Pow(0, n, evaluate=False)", False),
        ("Pow(0, 0, evaluate=False)", True),
        ("Pow(0, 1, evaluate=False)", True),
        ("Pow(0, S.Half, evaluate=False)", True),
        ("Pow(0, oo, evaluate=False)", True),
        ("Pow(0, p, evaluate=False)", True),
        ("Pow(zoo, -1, evaluate=False)", True),
        ("Pow(zoo, -S.Half, evaluate=False)", True),
        ("Pow(zoo, -2, evaluate=False)", True),
        ("Pow(zoo, 0, evaluate=False)", True),
        ("Pow(zoo, 1, evaluate=False)", False),
        ("Pow(zoo, S.Half, evaluate=False)", False),
        ("Pow(zoo, 2, evaluate=False)", False),
        ("Pow(Pow(0, -1, evaluate=False), -1, evaluate=False)", True),
        ("Pow(inf, -1, evaluate=False)", True),
        ("Pow(inf, -S.Half, evaluate=False)", True),
        ("Pow(inf, 0, evaluate=False)", True),
        ("Pow(inf, 2, evaluate=False)", False),
        ("Pow(inf, r, evaluate=False)", None),
        ("Pow(inf, rn, evaluate=False)", None),
        ("Pow(inf, rnp, evaluate=False)", True),
        ("Pow(inf, rp, evaluate=False)", False),
    ],
)
def test_exact_master_algebraicity(source, expected):
    ns = {
        "Pow": s.Pow,
        "S": s.S,
        "oo": s.oo,
        "zoo": s.zoo,
        "e": s.Symbol("e", algebraic=True),
        "n": s.Symbol("n", negative=True),
        "p": s.Symbol("p", nonnegative=True),
        "inf": s.Symbol("inf", infinite=True),
        "r": s.Symbol("r", rational=True),
        "rn": s.Symbol("rn", rational=True, nonzero=True),
        "rnp": s.Symbol("rnp", rational=True, nonpositive=True),
        "rp": s.Symbol("rp", rational=True, positive=True),
    }
    assert eval(source, ns).is_algebraic is expected


def test_pole_is_not_finite():
    assert s.Pow(0, -1, evaluate=False).is_finite is False


@pytest.mark.parametrize("exponent", [-1, -s.S.Half])
def test_negative_infinite_power_is_zero(exponent):
    base = s.Symbol("inf", infinite=True)
    expr = s.Pow(base, exponent, evaluate=False)
    assert expr.is_algebraic is True
    assert expr.is_zero is True


@pytest.mark.parametrize("k", range(-5, 6))
def test_irrational_symbol_integer_powers_do_not_inherit_irrationality(k):
    x = s.Symbol("x", irrational=True)
    rational = True if k == 0 else False if abs(k) == 1 else None
    assert (x**k).is_rational is rational
    assert (x**k).is_irrational is (None if rational is None else not rational)
