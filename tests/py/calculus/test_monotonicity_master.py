"""SymPy #28590: a derivative sign is only local across interior poles.

Pinned master: 33ba4758383a77c8a49a97f01ba08d7184fb59db.
The first test retains the complete original function, including duplicates.
"""

import importlib

import pytest
import sympy
import sympy_bela.sympy as sympy_bela
from sympy_bela.sympy import (
    FiniteSet,
    Interval,
    Rational,
    S,
    Symbol,
    is_decreasing,
    is_increasing,
    is_monotonic,
    is_strictly_decreasing,
    is_strictly_increasing,
    limit,
    oo,
    pi,
    singularities,
    tan,
)

x = Symbol("x")


# fmt: off
def test_monotonicity_with_interior_singularities():
    assert is_monotonic(tan(x), Interval(0, 5), x) is False
    assert is_increasing(tan(x), Interval(0, 5), x) is False

    assert is_monotonic(1/x, Interval(-1, 1), x) is False
    assert is_increasing(1/x, Interval(-1, 1), x) is False
    assert is_decreasing(1/x, Interval(-1, 1), x) is False

    assert is_increasing(tan(x), Interval(0, 1), x) is True
    assert is_increasing(tan(x), Interval.open(-pi/2, pi/2), x) is True

    assert is_decreasing(1/x, Interval.open(0, 1), x) is True
    assert is_decreasing(1/x, Interval(-1, Rational(-1, 10)), x) is True
    assert not is_decreasing(1/x, Interval(-1, 1), x)
    assert not is_increasing(1/x, Interval(-1, 1), x)
# fmt: on


def test_original_pole_endpoint_and_value_certificates():
    domain = Interval(0, 5)
    poles = FiniteSet(pi / 2, 3 * pi / 2)
    assert singularities(tan(x), x, domain) == poles
    assert domain.interior.intersect(poles) == poles
    assert singularities(1 / x, x, Interval(-1, 1)) == FiniteSet(0)

    # Open endpoints exclude both poles; closing either endpoint includes it.
    for left_open in [False, True]:
        for right_open in [False, True]:
            interval = Interval(-pi / 2, pi / 2, left_open, right_open)
            expected = []
            if not left_open:
                expected.append(-pi / 2)
            if not right_open:
                expected.append(pi / 2)
            sings = singularities(tan(x), x, interval)
            assert sings == FiniteSet(*expected)
            assert interval.interior.intersect(sings) == S.EmptySet

    assert singularities(1 / x, x, Interval.open(0, 1)) == S.EmptySet
    assert singularities(1 / x, x, Interval(0, 1)) == FiniteSet(0)
    assert singularities(1 / x, x, Interval(-1, Rational(-1, 10))) == S.EmptySet

    # Exact ordered value witnesses, independent of monotonicity algorithms.
    # tan rises locally but resets from +infinity to -infinity at each pole.
    assert 0 < pi / 4 < pi / 2 < 3 * pi / 4 < 5
    assert tan(0) < tan(pi / 4)
    assert tan(pi / 4) == 1 > -1 == tan(3 * pi / 4)
    assert 5 * pi / 4 < 3 * pi / 2 < 19 * pi / 12 < 5
    assert tan(5 * pi / 4) == 1 > tan(19 * pi / 12)
    for pole in [pi / 2, 3 * pi / 2]:
        assert limit(tan(x), x, pole, dir="-") == oo
        assert limit(tan(x), x, pole, dir="+") == -oo
    assert limit(1 / x, x, 0, dir="-") == -oo
    assert limit(1 / x, x, 0, dir="+") == oo
    assert -1 < 0 < Rational(1, 2) < 1
    assert (1 / x).subs(x, -1) < (1 / x).subs(x, 1)
    assert (1 / x).subs(x, Rational(1, 2)) > (1 / x).subs(x, 1)
    assert tan(x).diff(x).subs(x, pi / 4) == 2
    assert (1 / x).diff(x).subs(x, -1) == -1
    assert (1 / x).diff(x).subs(x, 1) == -1


PREDICATES = [
    is_monotonic,
    is_increasing,
    is_strictly_increasing,
    is_decreasing,
    is_strictly_decreasing,
]


@pytest.mark.parametrize("predicate", PREDICATES)
@pytest.mark.parametrize("scale,shift", [(-3, -2), (-1, 3), (1, 0), (2, 1)])
def test_affine_poles_reject_every_predicate(predicate, scale, shift):
    # Metamorphic controls: the repair must not recognize just tan(x) or 1/x.
    rational = scale / (x - shift)
    rational_domain = Interval(shift - 1, shift + 1)
    assert singularities(rational, x, rational_domain) == FiniteSet(shift)
    assert predicate(rational, rational_domain, x) is False

    trig = tan(scale * (x - shift))
    radius = pi / abs(scale)
    trig_domain = Interval(shift - radius, shift + radius)
    assert singularities(trig, x, trig_domain) == FiniteSet(
        shift - radius / 2, shift + radius / 2
    )
    assert predicate(trig, trig_domain, x) is False


@pytest.mark.parametrize("scale,shift", [(-3, -2), (-1, 3), (1, 0), (2, 1)])
def test_affine_pole_free_controls(scale, shift):
    rational = scale / (x - shift)
    rational_domain = Interval.open(shift, shift + 1)
    assert singularities(rational, x, rational_domain) == S.EmptySet
    assert is_monotonic(rational, rational_domain, x) is True
    decreasing = is_decreasing if scale > 0 else is_increasing
    strictly = is_strictly_decreasing if scale > 0 else is_strictly_increasing
    assert decreasing(rational, rational_domain, x) is True
    assert strictly(rational, rational_domain, x) is True

    radius = pi / (2 * abs(scale))
    trig_domain = Interval.open(shift - radius, shift + radius)
    trig = tan(scale * (x - shift))
    assert singularities(trig, x, trig_domain) == S.EmptySet
    assert is_monotonic(trig, trig_domain, x) is True
    increasing = is_increasing if scale > 0 else is_decreasing
    strictly = is_strictly_increasing if scale > 0 else is_strictly_decreasing
    assert increasing(trig, trig_domain, x) is True
    assert strictly(trig, trig_domain, x) is True


def test_nearby_continuous_and_parameter_controls():
    y = Symbol("y")
    assert is_monotonic(x**2 + y + 1, Interval(1, 2), x) is True
    assert is_monotonic(x**3 - 3 * x**2 + 4 * x, S.Reals) is True
    assert is_monotonic(-(x**2), S.Reals) is False
    assert is_increasing(1) is True
    assert is_decreasing(1) is True
    assert is_strictly_increasing(1) is False
    assert is_strictly_decreasing(1) is False
    # Keep 1.14's stationary-point criterion, not an unrelated calculus fix.
    assert is_monotonic(x**3, S.Reals) is False
    with pytest.raises(NotImplementedError, match="multivariate"):
        is_monotonic(x**2 + y + 1)


@pytest.mark.parametrize("rounding_name", ["floor", "ceiling"])
@pytest.mark.parametrize("slope", [-2, 2])
def test_rounded_affine_map_is_weakly_monotone_but_not_strict(rounding_name, slope):
    x = Symbol("x", real=True)
    f = getattr(sympy_bela, rounding_name)(slope * x + 1)
    domain = Interval(0, 2)
    assert is_increasing(f, domain, x) is (slope > 0)
    assert is_decreasing(f, domain, x) is (slope < 0)
    assert is_monotonic(f, domain, x) is True
    assert is_strictly_increasing(f, domain, x) is False
    assert is_strictly_decreasing(f, domain, x) is False


@pytest.mark.parametrize(
    "rounding_name, step",
    [("floor", Interval.Ropen(0, 1)), ("ceiling", Interval.Lopen(0, 1))],
)
def test_excluded_endpoint_can_remove_the_only_change_of_step(rounding_name, step):
    x = Symbol("x", real=True)
    f = getattr(sympy_bela, rounding_name)(x)
    assert is_decreasing(f, step, x) is True
    assert is_decreasing(f, Interval(0, 1), x) is False


def outcome(call):
    try:
        return ("ok", str(call()))
    except Exception as e:  # noqa: BLE001 -- reference exception parity
        return (type(e).__name__, str(e))


@pytest.mark.parametrize(
    "text,interval,symbol",
    [
        ("x**2", "Interval(0,oo)", None),
        ("x**2", "Reals", None),
        ("x**3", "Reals", None),
        ("-x**2", "Interval(-oo,0)", None),
        ("5", "Reals", None),
        ("x+y", "Reals", None),
        ("x+y", "Reals", "x"),
    ],
)
@pytest.mark.parametrize("python_callable", [False, True])
def test_monotonicity_helper(text, interval, symbol, python_callable):
    def run(lib):
        fn = importlib.import_module(
            f"{lib.__name__}.calculus.singularities"
        ).monotonicity_helper
        predicate = (
            (lambda d: d >= 0)
            if python_callable
            else lib.Lambda(lib.Symbol("t"), lib.Symbol("t") >= 0)
        )
        domain = lib.S.Reals if interval == "Reals" else lib.sympify(interval)
        var = None if symbol is None else lib.Symbol(symbol)
        return outcome(lambda: fn(lib.sympify(text), predicate, domain, var))

    assert run(sympy_bela) == run(sympy)
