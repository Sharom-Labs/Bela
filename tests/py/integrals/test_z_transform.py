"""The z-transform and its inverse, compared with the series that defines them."""

import pytest

from sympy_bela.sympy import (
    Abs,
    KroneckerDelta,
    Max,
    Rational,
    S,
    Sum,
    Symbol,
    binomial,
    cos,
    cosh,
    exp,
    factorial,
    log,
    oo,
    simplify,
    sin,
    sinh,
    symbols,
)
from sympy_bela.sympy.integrals.transforms import inverse_z_transform, z_transform

n, z, a, b = symbols("n z a b")
w = Symbol("w", real=True)
VALUES = {a: Rational(2, 5), b: Rational(-3, 7), w: Rational(6, 5)}

SEQUENCES = [
    S.Zero,
    S.One,
    n,
    n**2 - 3 * n + 5,
    a**n,
    n * a**n,
    n**3 * b ** (2 * n + 1),
    exp(-a * n),
    2 ** (-n) * sin(w * n),
    sin(w * n + b),
    cos(w * n - b),
    n * cos(w * n),
    sinh(a * n + b),
    a**n * cosh(b * n),
    a**n / factorial(n),
    n**2 * a**n / factorial(n),
    KroneckerDelta(n, 3),
    n**2 * KroneckerDelta(n, 2) + (-1) ** n,
    binomial(n, 3) * a**n,
]


@pytest.mark.parametrize("f", SEQUENCES, ids=str)
def test_transform_is_the_sum_of_its_series(f):
    value, radius, condition = z_transform(f, n, z)
    assert condition == S.true
    assert z_transform(f, n, z, noconds=True) == value
    point = 7 + 2j
    assert Abs(point) > radius.subs(VALUES).evalf()
    terms = [f.subs(VALUES).subs(n, k).evalf(30) * S(point) ** -k for k in range(90)]
    expected = complex(sum(terms, S.Zero))
    assert complex(value.subs(VALUES).subs(z, point).evalf(30)) == pytest.approx(
        expected, rel=1e-12, abs=1e-12
    )


@pytest.mark.parametrize("f", SEQUENCES, ids=str)
def test_inverse_gives_back_the_sequence(f):
    back = inverse_z_transform(z_transform(f, n, z, noconds=True), z, n)
    for k in range(7):
        expected = complex(f.subs(VALUES).subs(n, k).evalf(30))
        found = complex(back.subs(VALUES).subs(n, k).evalf(30))
        assert found == pytest.approx(expected, rel=1e-12, abs=1e-12), (k, back)


@pytest.mark.parametrize(
    ("transform", "first"),
    [
        (z / (z**2 - z - 1), [0, 1, 1, 2, 3, 5, 8]),
        (z**2 / (z**2 + 1), [1, 0, -1, 0, 1, 0, -1]),
        (z / (z**2 + 1) ** 2, [0, 0, 0, 1, 0, -2, 0]),
        (1 / z**2 + 3, [3, 0, 1, 0, 0, 0, 0]),
        (z / (z**2 + z + 1), [0, 1, -1, 0, 1, -1, 0]),
        ((z + 1) / (z * (z - 2)), [0, 1, 3, 6, 12, 24, 48]),
    ],
    ids=str,
)
def test_inverse_of_rational_functions(transform, first):
    f = inverse_z_transform(transform, z, n)
    assert [complex(f.subs(n, k).evalf(30)) for k in range(7)] == pytest.approx(
        first, abs=1e-12
    )


def test_textbook_forms():
    assert simplify(z_transform(n, n, z, noconds=True) - z / (z - 1) ** 2) == 0
    assert z_transform(a**n, n, z) == (z / (z - a), Abs(a), True)
    assert z_transform(a**n + b**n, n, z)[1] == Max(Abs(a), Abs(b))
    assert inverse_z_transform(z / (z - a), z, n) == a**n


def test_no_closed_form_leaves_the_sum():
    f = log(n + 1) ** 3
    assert z_transform(f, n, z) == Sum(f * z ** (-n), (n, 0, oo))


@pytest.mark.parametrize("transform", [z, z**2 / (z - 1) + z**3], ids=str)
def test_inverse_rejects_a_sequence_that_starts_before_zero(transform):
    with pytest.raises(ValueError, match="starts at index 0"):
        inverse_z_transform(transform, z, n)


def test_inverse_without_a_method():
    with pytest.raises(NotImplementedError):
        inverse_z_transform(sin(1 / z), z, n)


def test_symbols_must_differ():
    with pytest.raises(ValueError, match="different symbols"):
        z_transform(n, n, n)
    with pytest.raises(ValueError, match="must not contain"):
        z_transform(z * n, n, z)


def test_names_are_not_added_to_sympy():
    import sympy_bela.sympy as sympy

    assert "z_transform" not in sympy.__all__
