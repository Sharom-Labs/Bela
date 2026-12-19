"""Ordinary-ring Laurent results required by master #30706."""

import pytest
from sympy_bela.sympy import QQ
from sympy_bela.sympy.polys.ring_series import (
    rs_cot,
    rs_diff,
    rs_mul,
    rs_pow,
    rs_series_inversion,
    rs_trunc,
)
from sympy_bela.sympy.polys.rings import ring


def test_issue_30705_ordinary_ring_complete():
    r, x = ring("x", QQ)
    p = x + x**2
    power = rs_pow(p, -2, x, 3)
    assert power == rs_series_inversion(p**2, x, 3)
    expected = {(2,): QQ(5), (1,): QQ(-4), (0,): QQ(3), (-1,): QQ(-2), (-2,): QQ(1)}
    assert type(power) is type(x)
    assert power.ring == r
    assert power.to_dict() == expected
    assert list(power.items()) == list(expected.items())
    assert str(power) == "5*x**2 - 4*x + 3 - 2*x**(-1) + x**(-2)"
    assert r.from_dict(power.to_dict()) == power
    assert r(power.to_dict()) == power
    assert r(power) == power


def test_cotangent_ordinary_ring_laurent_example():
    r, x = ring("x", QQ)
    result = rs_cot(x, x, 5)
    assert result == r.from_dict({(3,): -QQ(1, 45), (1,): -QQ(1, 3), (-1,): QQ(1)})
    assert str(result) == "-1/45*x**3 - 1/3*x + x**(-1)"
    assert type(result) is type(x)


def test_laurent_mapping_and_arithmetic():
    r, x = ring("x", QQ)
    p = rs_series_inversion(x + x**2, x, 3)
    assert list(p) == [(2,), (1,), (0,), (-1,)]
    assert list(p.keys()) == list(p)
    assert list(p.values()) == [-QQ(1), QQ(1), -QQ(1), QQ(1)]
    assert p[(-1,)] == QQ(1)
    assert (-1,) in p
    assert p.get((-7,)) is None
    q = p.copy()
    assert q == p and hash(q) == hash(p)
    q[(-7,)] = QQ(3)
    assert q[(-7,)] == QQ(3) and (-7,) not in p
    del q[(-7,)]
    assert q == p
    assert p * x == r.from_dict({(3,): -QQ(1), (2,): QQ(1), (1,): -QQ(1), (0,): QQ(1)})
    assert p - p == 0
    assert rs_diff(p, x) == r.from_dict({(1,): -QQ(2), (0,): QQ(1), (-2,): -QQ(1)})
    assert rs_mul(p, x, x, 3) == x**2 - x + 1
    q.clear()
    assert q == 0 and not q


def test_negative_valuation_ordinary_ring():
    r, x = ring("x", QQ)
    p = r.from_dict({(-5,): QQ(1), (-4,): QQ(1)})
    assert rs_pow(p, -1, x, 3) == 0
    assert rs_pow(p, -1, x, 7) == -(x**6) + x**5


@pytest.mark.parametrize("power", [10**30, -(10**30)])
def test_wide_integer_truncation_is_exact(power):
    r, x = ring("x", QQ)
    p = r.from_dict({(power,): QQ(2)})
    assert rs_trunc(p, x, 3) == (0 if power > 0 else p)
    assert p[(power,)] == QQ(2)
    assert r.from_terms(p.items()) == p
