"""Exact scalar-state/relative-continuity certificates, not master snapshots.

#28402's three closed endpoints are wrong: at a zero exponent the value
is 1, whereas positive-exponent sequences have value 0. #30841's exact
negative-exponent obstruction sets are useful but are not continuity sets.
"""

import pytest
from sympy_bela.sympy import (
    Dummy,
    FiniteSet,
    Function,
    I,
    Interval,
    Rational,
    S,
    Symbol,
    Union,
    cos,
    floor,
    oo,
    pi,
    sin,
    singularities,
)
from sympy_bela.sympy.calculus.util import continuous_domain


@pytest.mark.parametrize("name", ["x", "independent", "rotation"])
def test_all_original_28402_inputs_and_complete_corrected_sets(name):
    # Preserve the originals' distinct assumptions: singularities uses real x;
    # continuous_domain uses an unassumed x with explicit real domain.
    r = Symbol(name, real=True)
    assert singularities(0**r, r) == Interval.open(-oo, 0)
    assert singularities(0 ** (r - 1), r) == Interval.open(-oo, 1)
    assert singularities(0 ** (r + 1) / (r - 2), r) == Union(
        Interval.open(-oo, -1), FiniteSet(2)
    )
    x = Symbol(name)
    assert continuous_domain(0**x, x, S.Reals) == Interval.open(0, oo)
    assert continuous_domain(0 ** (x + 1), x, S.Reals) == Interval.open(-1, oo)
    assert continuous_domain(0 ** (x + 1) / (x - 2), x, S.Reals) == Union(
        Interval.open(-1, 2), Interval.open(2, oo)
    )


def test_full_30841_neighbor_inputs():
    x = Symbol("x", real=True)
    assert singularities(0 ** (x - 1), x, Interval(2, 5)) == S.EmptySet
    assert singularities(0 ** (1 - x**2), x) == Union(
        Interval.open(-oo, -1), Interval.open(1, oo)
    )
    assert singularities(0 ** ((x - 1) ** 2 + 1), x) == S.EmptySet
    assert singularities((x - 2) ** (x - 3), x) == FiniteSet(2)
    assert singularities((x * x - 4) ** (x - 1), x) == FiniteSet(-2)
    assert singularities((x - 2) ** (1 - x), x) == FiniteSet(2)
    assert singularities((x - 2) ** (x - 2), x) == S.EmptySet
    assert 0 in singularities(sin(x) ** (x - 1), x, S.Reals)
    assert continuous_domain((x - 2) ** (1 - x), x, S.Reals) == Interval.open(2, oo)


@pytest.mark.parametrize("shift", [-3, 0, Rational(2, 3)])
def test_squares_and_canonical_infinite_base_keep_exact_isolated_points(shift):
    x = Dummy("user")
    z = x - shift
    isolated = FiniteSet(shift)
    assert continuous_domain(0 ** (z * z), x, S.Reals) == S.Reals - isolated
    # Ordinary construction produces zoo**(z*z); do not hold/rewrite the input.
    f = 0 ** (-z * z)
    assert f.subs(x, shift) == 1
    assert f.subs(x, shift + Rational(1, 7)) == S.ComplexInfinity
    assert continuous_domain(f, x, S.Reals) == isolated
    assert singularities(f, x, S.Reals) == S.Reals - isolated
    assert continuous_domain(0 ** (z * z + 1), x, S.Reals) == S.Reals


def test_higher_polynomial_cells_and_disconnected_finite_domains():
    x = Symbol("x")
    assert continuous_domain(0 ** (x * (x - 1) * (x + 1)), x, S.Reals) == Union(
        Interval.open(-1, 0), Interval.open(1, oo)
    )
    roots = FiniteSet(-1, 1)
    assert continuous_domain(0 ** ((x * x - 1) ** 2), x, S.Reals) == S.Reals - roots
    assert continuous_domain(0 ** (-((x * x - 1) ** 2)), x, S.Reals) == roots
    assert continuous_domain(0 ** (1 - x * x), x, S.Reals) == Interval.open(-1, 1)


def test_clip_before_closure_and_isolated_domain_points():
    x = Symbol("x")
    f = 0**x
    assert continuous_domain(f, x, Interval(-2, 0)) == FiniteSet(0)
    assert continuous_domain(f, x, FiniteSet(-1, 0, 1)) == FiniteSet(0, 1)
    d = Union(Interval(-2, 0), Interval(1, 3))
    assert continuous_domain(f, x, d) == Union(FiniteSet(0), Interval(1, 3))
    assert continuous_domain(f, x, Interval.open(0, 1)) == Interval.open(0, 1)
    assert continuous_domain(f, x, S.EmptySet) == S.EmptySet
    assert singularities(f, x, Interval(-2, 0)) == Interval.Ropen(-2, 0)


@pytest.mark.parametrize("kind", ["linear", "cosine", "reciprocal", "hole"])
def test_whole_expression_states_not_atom_domain_intersections(kind):
    x = Symbol("x")
    p = 0**x
    if kind == "linear":
        f, expected = x * p, Interval(0, oo)
    elif kind == "cosine":
        f, expected = cos(2 * pi * p), Interval(0, oo)
    elif kind == "reciprocal":
        f, expected = 1 / (1 + p), S.Reals - FiniteSet(0)
        # Negative-state cells become finite in the WHOLE expression.
        assert f.subs(x, -Rational(1, 7)) == 0
        assert f.subs(x, 0) == S.Half
        assert f.subs(x, Rational(1, 7)) == 1
    else:
        f = x * p / (x - 1)
        expected = Union(Interval.Ropen(0, 1), Interval.open(1, oo))
        # Branch cancellation is not a license to fill this original hole.
        assert f.subs(x, 1) is S.NaN
    assert continuous_domain(f, x, S.Reals) == expected


@pytest.mark.parametrize("offset", [-2, 0, 3])
def test_exact_endpoint_sequences_and_completeness_certificates(offset):
    x = Symbol("x")
    n = Symbol("n", integer=True, positive=True)
    f = 0 ** (x - offset)
    assert f.subs(x, offset) == 1
    assert f.subs(x, offset + 1 / n) == 0
    assert f.subs(x, offset - Rational(1, 7)) == S.ComplexInfinity
    result = continuous_domain(f, x, S.Reals)
    assert result == Interval.open(offset, oo)
    assert not result.contains(offset)
    for j in range(1, 6):
        p = offset + Rational(1, j)
        assert result.contains(p)
        assert f.subs(x, p) == 0
    assert continuous_domain((x - offset) * f, x, S.Reals) == Interval(offset, oo)


def test_original_pr_body_examples():
    t = Symbol("t", real=True)
    h = -(0 ** (t + 1)) / (t + 1)
    assert singularities(h, t) == Interval(-oo, -1)
    assert continuous_domain(h, t, S.Reals) == Interval.open(-1, oo)
    g = 0 ** (t + 1) / (t - 1)
    assert g.subs(t, -1) == -S.Half
    assert continuous_domain(g, t, S.Reals) == Union(
        Interval.open(-1, 1), Interval.open(1, oo)
    )


def test_parameter_identity_and_unknown_parameters_are_not_assumed_real():
    x = Dummy("same")
    a = Dummy("same", real=True)
    f = 0 ** ((x - a) ** 2)
    result = continuous_domain(f, x, S.Reals)
    assert result == Union(Interval.open(-oo, a), Interval.open(a, oo))
    assert result.free_symbols == {a}
    assert continuous_domain((x - a) * f, x, S.Reals) == S.Reals
    clipped = Interval(a - 1, a + 1)
    assert continuous_domain(f, x, clipped) == Union(
        Interval.Ropen(a - 1, a), Interval.Lopen(a, a + 1)
    )
    scale = Symbol("scale", positive=True)
    assert continuous_domain(0 ** (scale * (x - a)), x, S.Reals) == Interval.open(a, oo)
    unknown = Symbol("unknown")
    with pytest.raises(NotImplementedError):
        continuous_domain(0 ** (x + unknown), x, S.Reals)
    assert unknown.is_real is None


def test_unsupported_and_scalar_conventions_are_not_redefined():
    x = Symbol("x", real=True)
    with pytest.raises(NotImplementedError):
        continuous_domain(0 ** (floor(x) + 2), x, S.Reals)
    with pytest.raises(NotImplementedError):
        continuous_domain(0 ** (x + sin(x)), x, S.Reals)
    with pytest.raises(NotImplementedError):
        continuous_domain(0**x, x, S.Complexes)
    f = Function("opaque")
    with pytest.raises(NotImplementedError):
        continuous_domain(0 ** f(x), x, S.Reals)
    assert S.Zero**S.Zero == S.One
    assert 0 ** (1 + I) is S.NaN
    assert 0**I is S.NaN
    assert 0 ** (-1 + I) is S.NaN
    # An unaffected existing power must not acquire the isolated atom's jump.
    assert continuous_domain(x**x, x, S.Reals) == Interval(0, oo)
    assert singularities(2 ** (I * x), x) == S.EmptySet
