"""Convergence tests must not read an upper bound as the size of a term."""

import pytest
import sympy_bela.sympy as s

k = s.Symbol("k", integer=True, positive=True)
x = s.Symbol("x")


def verdict(f, method="is_convergent"):
    try:
        return bool(getattr(s.Sum(f, (k, 1, s.oo)), method)())
    except NotImplementedError:
        return None


@pytest.mark.parametrize(
    "f",
    [
        s.sin(k) / k,
        s.cos(k) / k,
        s.sin(2 * k) / s.sqrt(k),
        1 - s.cos(1 / k),
        s.sin(k) / k**2,
    ],
)
def test_never_called_divergent(f):
    assert verdict(f) is not False


def test_dirichlet():
    assert verdict(s.sin(k) / k) is True
    assert verdict(s.sin(k) / k, "is_absolutely_convergent") is not True


# A power or product of waves can have a nonzero mean, which decides.
@pytest.mark.parametrize(
    "f, value",
    [
        (s.sin(k) ** 2 / k, False),
        ((-1) ** k * s.cos(s.pi * k / 2) ** 2 / k, False),
        ((-1) ** k * s.sin((s.pi - 1) * k) * s.sin(k) / k, False),
        ((1 + s.sin(k)) / k, False),
        ((-1) ** k * s.sin(k) ** 2 / k, True),
        ((2 * s.sin(k) ** 2 - 1) / k, True),
        # The nonzero mean 1/2 leaves a divergent harmonic tail.
        ((3 * s.sin(k) ** 2 - 1) / k, False),
        (s.cos(2 * k) * s.sin(k) / k, True),
        (s.sin(k) ** 2 / k**2, True),
    ],
)
def test_mean_of_the_wave(f, value):
    assert verdict(f) is value


def test_open_case_stays_open():
    assert verdict(s.tan(k) / k**2) is None


@pytest.mark.parametrize(
    "f, value", [(1 / k, False), (1 / k**2, True), (1 / (k * s.log(k + 1)), False)]
)
def test_definite_terms_are_still_decided(f, value):
    assert verdict(f) is value


def test_order_keeps_recurring_poles():
    for f in (s.tan(x), 1 / s.cos(x)):
        assert s.Order(f, (x, s.oo)) != s.Order(1, (x, s.oo))
    assert s.Order(s.sin(x), (x, s.oo)) == s.Order(1, (x, s.oo))


@pytest.mark.parametrize(("size", "converges"), [(k, True), (s.sqrt(k), False), (k**2, True)])
def test_a_sign_in_the_denominator_is_no_error(size, converges):
    term = (-1) ** k / (size + (-1) ** k)
    try:
        found = bool(s.Sum(term, (k, 2, s.oo)).is_convergent())
    except NotImplementedError:
        return
    assert found is converges
