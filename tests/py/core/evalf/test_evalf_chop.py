"""``chop`` drops small parts of the result, and nothing on the way to it."""

import mpmath
import pytest
import sympy_bela.sympy as s

R = s.Rational
SMALL = [None, 17, 40]


def values(m, number, h):
    """The same expressions for bela (`m = s`) and for mpmath."""
    i, half = m.mpc(0, 1) if m is mpmath else s.I, number(1) / 2
    difference = m.sqrt(2 + h) - m.sqrt(2)
    return {
        "square roots": difference,
        "logarithms": m.log(3 + h) - m.log(3),
        "sines": m.sin(1 + h) - m.sin(1),
        "four terms": m.sqrt(2 + h) + m.sqrt(3) - m.sqrt(3 + h) - m.sqrt(2),
        "nested": m.sqrt(5 + 2 * m.sqrt(6)) - m.sqrt(2) - m.sqrt(3) + h,
        "gamma": m.gamma(half / 2 + h) - m.gamma(half / 2),
        "imaginary part": 1 + i * difference,
        "real part": difference + i,
        "both parts": (1 + i) * difference,
        "complex roots": m.sqrt(3 + 5 * i + h) - m.sqrt(3 + 5 * i),
        "circle": m.exp(i * (1 + h)) - m.exp(i),
        "small factor": m.sqrt(number(10) ** 40 + 1 + h) / number(10) ** 20,
        "large factor": difference * number(10) ** 20,
        "very large factor": difference * number(10) ** 200,
        "logarithm of a small number": m.log((1 + h) / number(10) ** 89),
    }


def exact(name, power):
    with mpmath.workdps(400):
        h = mpmath.mpf(10) ** -power if power else mpmath.mpf(0)
        return mpmath.mpc(values(mpmath, mpmath.mpf, h)[name])


def number(e):
    return mpmath.mpf(0) if e == 0 else mpmath.make_mpf(tuple(e._mpf_))


@pytest.mark.parametrize("chop", [False, True])
@pytest.mark.parametrize("power", SMALL)
@pytest.mark.parametrize("name", list(values(s, s.Integer, 0)))
def test_no_wrong_digits(name, power, chop):
    e = values(s, s.Integer, R(1, 10**power) if power else 0)[name]
    want = exact(name, power)
    with mpmath.workdps(60):
        # An exact zero is only rounding error in `want`.
        size = abs(want) if abs(want) > mpmath.mpf(10) ** -150 else 0
        for digits in range(1, 16):
            got = s.N(e, digits, chop=chop)
            unit = mpmath.mpf(10) ** (1 - digits)
            for part, wanted in zip(got.as_real_imag(), (want.real, want.imag)):
                if abs(wanted) < mpmath.mpf(10) ** -150:
                    wanted = mpmath.mpf(0)
                if abs(number(part) - wanted) <= abs(wanted) * unit:
                    continue
                if part == 0:
                    # Dropped: small, or small beside the other part.
                    assert abs(wanted) <= max(unit if chop else 0, size * unit)
                else:
                    # Fewer digits than asked, down to none ("0.e-20"): the
                    # part has the precision that it is right to.
                    assert part._prec < s.N(s.pi, digits)._prec, (digits, got)
                    error = abs(number(part) - wanted)
                    assert error <= abs(number(part)) * 2 ** (3 - part._prec)


def test_a_small_number_inside():
    assert abs(s.N(s.sqrt(10**6 + 1) / 1000, 1, chop=True) - 1) < 0.01
    assert s.N(s.sqrt(2) - s.sqrt(2 * 10**40 + 1) / 10**20, 15, chop=True) == 0


def test_tolerance_is_for_the_result():
    e = s.sqrt(10**6 + 1) / 1000
    assert abs(e.evalf(chop=0.01) - 1) < 1e-6
    assert (e / 1000).evalf(chop=0.01) == 0
    assert (e / 1000).evalf(chop=1e-6) == (e / 1000).evalf()


def test_strict():
    zero = s.sqrt(5 + 2 * s.sqrt(6)) - s.sqrt(2) - s.sqrt(3)
    assert zero.evalf(strict=True, chop=True) == 0
    with pytest.raises(s.PrecisionExhausted):
        zero.evalf(strict=True)


def test_a_zero_beside_a_large_factor():
    zero = s.sqrt(5 + 2 * s.sqrt(6)) - s.sqrt(2) - s.sqrt(3)
    for digits in range(1, 16):
        assert (zero * s.exp(1000)).evalf(digits, chop=True) == 0
        # Not worth 10**9 bits: no digits are given.
        assert (zero * s.exp(10**9)).evalf(digits, chop=True)._prec == 1
