"""Constant jumps, not shifted polynomials: independent real-path certificates."""

from itertools import pairwise

import mpmath as mp
import pytest
import sympy_bela.sympy as s
from sympy_bela.sympy.integrals.integrals import _add_atan_floor_terms as correct


@pytest.mark.parametrize("degree", range(1, 10))
def test_polynomial_jump_is_the_difference_at_plus_and_minus_pi_over_two(degree):
    x = s.Symbol("x", real=True)
    anti = s.atan(s.tan(x)) ** degree / degree
    jump = ((s.pi / 2) ** degree - (-s.pi / 2) ** degree) / degree
    expected = anti + jump * s.floor((x + s.pi / 2) / s.pi)
    assert s.expand(correct(anti, x) - expected) == 0


def piecewise_certificate(power, lower, upper):
    """Integrate (x-k*pi)**power on each principal-tangent branch exactly."""
    sign = 1
    if lower > upper:
        lower, upper, sign = upper, lower, -1
    cuts = [s.Integer(lower)]
    with mp.workdps(60):
        for k in range(-5, 6):
            if lower < (mp.mpf(k) + mp.mpf("0.5")) * mp.pi < upper:
                cuts.append((s.Rational(2 * k + 1, 2)) * s.pi)
    cuts.append(s.Integer(upper))
    result = s.S.Zero
    for a, b in pairwise(cuts):
        with mp.workdps(60):
            midpoint = mp.mpf(str(((a + b) / 2).evalf(60)))
            branch = int(mp.floor((midpoint + mp.pi / 2) / mp.pi))
        result += (
            (b - branch * s.pi) ** (power + 1) - (a - branch * s.pi) ** (power + 1)
        ) / (power + 1)
    return sign * result


@pytest.mark.parametrize("power", [1, 2])
@pytest.mark.parametrize(
    "lower,upper", [(1, 2), (-2, -1), (-2, 2), (0, 4), (1, 5), (5, -2)]
)
@pytest.mark.parametrize("real", [False, True])
def test_definite_integrals_match_independent_piecewise_polynomial_certificate(
    power, lower, upper, real
):
    x = s.Symbol("x", real=True) if real else s.Symbol("x")
    actual = s.integrate(s.atan(s.tan(x)) ** power, (x, lower, upper))
    expected = piecewise_certificate(power, lower, upper)
    assert s.expand(actual - expected) == 0


@pytest.mark.parametrize(
    "arg",
    [
        "tan(x)+tan(2*x)",
        "tan(x)+tan(3*x)",
        "2*tan(x)-tan(3*x)",
        "tan(x)-3*tan(3*x)",
        "tan(x/2)+cot(x/3)",
        "tan(x)-cot(x)",
    ],
)
def test_shared_poles_have_one_residue_jump_not_a_sum_of_jumps(arg):
    x = s.Symbol("x", real=True)
    anti = s.atan(s.sympify(arg, locals={"x": x}))
    result = correct(anti, x)
    # High-precision one-sided continuity certificates at every pole in (-4,4).
    for fraction in [
        s.Rational(1, 6),
        s.Rational(1, 4),
        s.Rational(1, 2),
        s.Rational(3, 4),
        s.S.One,
    ]:
        for sign in [-1, 1]:
            point = sign * fraction * s.pi
            epsilon = s.Rational(1, 10**30)
            delta = result.subs(x, point + epsilon) - result.subs(x, point - epsilon)
            assert abs(float(delta.evalf(70))) < 1e-25


@pytest.mark.parametrize(
    "source",
    [
        "x*atan(tan(x))",
        "atan(tan(x))**2",
        "exp(atan(tan(x)))",
        "atan(x*tan(x))",
        "atan(tan(x)-sec(x))",
        "atan(2*cot(x)+1/x)",
        "atan(tan(x)+tan(3*x)+tan(5*x))",
        "atan(tan(x)+tan(sqrt(2)*x))",
    ],
)
def test_unsafe_or_zero_jumps_do_not_get_a_speculative_correction(source):
    x = s.Symbol("x", real=True)
    anti = s.sympify(source, locals={"x": x})
    assert correct(anti, x) == anti


def test_complex_paths_and_indefinite_integrals_have_no_real_floor_terms():
    x = s.Symbol("x")
    anti = s.atan(s.tan(x))
    assert correct(anti, x) == anti
    for value in [1 / (2 + s.cos(x)), 1 / (2 - s.cos(x))]:
        assert not s.integrate(value, x).has(s.floor)


def test_piecewise_branches_keep_their_conditions_and_pair_node_type():
    x, y = s.symbols("x y", real=True)
    anti = s.Piecewise((s.atan(s.tan(x)), y > 0), (x, True))
    expected = s.Piecewise((correct(s.atan(s.tan(x)), x), y > 0), (x, True))
    assert correct(anti, x) == expected
