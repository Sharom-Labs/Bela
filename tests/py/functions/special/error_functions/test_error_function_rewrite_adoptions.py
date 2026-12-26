"""PR #30353 rewrites of li, erfi and Ei, checked numerically across branch
cuts, independently of SymPy 1.14."""

import mpmath as m
import pytest
import sympy_bela.sympy as s
from flint import acb, arb, ctx


def numerical_value(expression):
    real, imag = expression.evalf(70).as_real_imag()
    return m.mpc(str(real), str(imag))


@pytest.mark.parametrize("target", [s.Si, s.Ci, s.Shi, s.Chi])
@pytest.mark.parametrize(
    "point", ["1/4", "9/8", "3", "-2", "2*I", "-2*I", "1+2*I", "-1+I", "-2-3*I"]
)
def test_li_rewrites_across_branch_cuts(target, point):
    # PR #30353's real, imaginary and quadrant samples; no 1.14 oracle.
    with m.workdps(80):
        z = s.Symbol("z")
        value = s.sympify(point)
        real, imag = value.as_real_imag()
        source = m.mpc(str(real.evalf(80)), str(imag.evalf(80)))
        actual = numerical_value(s.li(z).rewrite(target).subs(z, value))
        assert abs(actual - m.li(source)) < m.mpf("1e-60")


@pytest.mark.parametrize(
    "point", ["3/4", "2", "-2", "I", "-2*I", "1+I", "-1+I", "-2-I"]
)
def test_erfi_expint_rewrite_across_branch_cuts(point):
    with m.workdps(80):
        z = s.Symbol("z")
        value = s.sympify(point)
        real, imag = value.as_real_imag()
        source = m.mpc(str(real.evalf(80)), str(imag.evalf(80)))
        actual = numerical_value(s.erfi(z).rewrite(s.expint).subs(z, value))
        assert abs(actual - m.erfi(source)) < m.mpf("1e-60")


# An unrestricted Ei-to-li rewrite must preserve the logarithm sheet.
@pytest.mark.parametrize("imag", [-7, -4, 0, 2, 4, 7])
def test_ei_li_rewrite_keeps_logarithm_sheet(imag):
    z = s.Symbol("z")
    f = s.Ei(z).rewrite(s.li).subs(z, 1 + imag * s.I).evalf(65)
    with ctx.workprec(180):
        expected = acb(1, imag).ei()
        actual = acb(str(s.re(f)), str(s.im(f)))
        assert abs(actual - expected) < arb("1e-48")


def test_ei_rewrite_preserves_the_lift_at_the_negative_axis():
    p = s.Symbol("p", positive=True)
    with m.workdps(80):
        for turn in (-1, 1, 3):
            lifted = s.Ei(p * s.exp_polar(turn * s.I * s.pi)).rewrite(s.Si)
            for point in (s.S.Half, s.Integer(2)):
                expected = m.ei(-m.mpf(str(point.evalf(80)))) + turn * m.j * m.pi
                actual = numerical_value(lifted.subs(p, point))
                assert abs(actual - expected) < m.mpf("1e-65")
