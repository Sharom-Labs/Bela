"""#29711: do not discard the minus sign in the reciprocal inverse identity."""

import mpmath as mp
import pytest
import sympy
import sympy_bela.sympy as s


def test_original_negative_cosecant():
    assert s.asec(-s.csc(1)) == 1 + s.pi / 2
    assert sympy.asec(-sympy.csc(1)) == -1 + sympy.pi / 2  # 1.14 bug.
    # Principal-value certificate: cos(1+pi/2) = -sin(1), and 0<1+pi/2<pi.
    answer = s.asec(-s.csc(1))
    assert s.cos(answer) == -s.sin(1)
    assert 0 < answer < s.pi
    assert sympy.cos(sympy.asec(-sympy.csc(1))) == sympy.sin(1)


@pytest.mark.parametrize(
    "angle",
    [
        s.S(1),
        s.S(-1),
        s.S(2),
        s.S(4),
        s.Rational(1, 3),
        s.pi / 7,
        -s.pi / 7,
        s.S(10),
        s.S(-10),
        s.Rational(113, 10),
    ],
)
@pytest.mark.parametrize("sign", [-1, 1])
def test_principal_branch_across_real_angle_sectors(angle, sign):
    value = s.asec(sign * s.csc(angle))
    # acos(sign*sin(angle)) fixes the principal range [0,pi]. Independent
    # mpmath values catch both lost signs and invalid period extraction.
    with mp.workdps(80):
        a = mp.mpf(str(angle.evalf(75)))
        expected = s.Float(str(mp.acos(sign * mp.sin(a))), 75)
    assert abs((value.evalf(50) - expected).evalf(50)) < s.Float("1e-45")
    assert 0 <= value <= s.pi
    assert value == s.pi / 2 - sign * s.asin(s.sin(angle))


def test_noncomparable_and_other_inverse_identities_are_unchanged():
    for kwargs in ({}, {"real": True}, {"positive": True}):
        x, oldx = s.Symbol("x", **kwargs), sympy.Symbol("x", **kwargs)
        for sign in [-1, 1]:
            assert str(s.asec(sign * s.csc(x))) == str(
                sympy.asec(sign * sympy.csc(oldx))
            )
    for angle in (s.S(1), s.S(2), s.pi / 7):
        oldangle = sympy.sympify(str(angle))
        for sign in [-1, 1]:
            assert str(s.asec(sign * s.sec(angle))) == str(
                sympy.asec(sign * sympy.sec(oldangle))
            )
            assert str(s.acsc(sign * s.csc(angle))) == str(
                sympy.acsc(sign * sympy.csc(oldangle))
            )
    assert str(s.asec(-s.csc(s.I))) == str(sympy.asec(-sympy.csc(sympy.I)))
