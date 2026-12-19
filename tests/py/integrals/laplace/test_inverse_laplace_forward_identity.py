"""Inverse/forward unilateral Laplace composition for ordinary functions."""

import pytest
import sympy_bela.sympy as s


@pytest.mark.parametrize("rename", [False, True])
@pytest.mark.parametrize("conditions", [False, True])
def test_inverse_forward_identity_renames_time_and_retains_causality(
    rename, conditions
):
    source = s.Dummy("u", real=True)
    target = s.Symbol("t", real=True) if rename else source
    frequency = s.Symbol("z")
    a = s.Symbol("a", positive=True)
    f, g = s.Function("f"), s.Function("g")
    original = a * f(source) + g(source + a)
    forward = s.LaplaceTransform(original, source, frequency)
    expected = (a * f(target) + g(target + a)) * s.Heaviside(target)
    result = s.inverse_laplace_transform(
        forward, frequency, target, noconds=not conditions
    )
    assert result == ((expected, s.S.true) if conditions else expected)


@pytest.mark.parametrize("power", [0, 1, 2, 3])
def test_polynomial_composition_values_on_both_sides_of_origin(power):
    u, t = s.symbols("u t", real=True)
    z = s.Symbol("z")
    result = s.inverse_laplace_transform(s.LaplaceTransform(u**power + 2, u, z), z, t)
    for point in [-3, -1, 1, 2, 4]:
        assert result.subs(t, point).doit() == (point**power + 2 if point > 0 else 0)
    if power > 0:
        assert result.subs(t, 0).doit() == 1


def test_frequency_and_time_shift_guards_are_not_confused():
    u, t, z, w = s.symbols("u t z w")
    f = s.Function("f")
    forward = s.LaplaceTransform(f(u), u, z)
    assert s.inverse_laplace_transform(forward, w, t) == forward * s.DiracDelta(t)
    shifted = s.LaplaceTransform(f(u), u, z - 2)
    assert s.inverse_laplace_transform(shifted, z, t) == s.InverseLaplaceTransform(
        shifted, z, t, None
    )


def test_explicit_distributions_are_not_multiplied_by_endpoint_heaviside():
    u, t, z = s.symbols("u t z")
    source = s.LaplaceTransform(s.DiracDelta(u), u, z)
    # Unilateral L(delta)=1 and inverse L(1)=delta, not H(t)*delta(t).
    # Keep the old unevaluated form rather than applying an ordinary-function
    # composition rule to an explicit distribution.
    result = s.inverse_laplace_transform(source, z, t)
    assert result == s.InverseLaplaceTransform(source, z, t, None)
    assert s.laplace_transform(s.DiracDelta(u), u, z, noconds=True) == 1
    assert s.inverse_laplace_transform(1, z, t) == s.DiracDelta(t)
