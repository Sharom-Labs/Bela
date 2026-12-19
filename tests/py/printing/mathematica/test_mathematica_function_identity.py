"""Preserve function identities, not just a plausible target spelling.

Wolfram's HurwitzLerchPhi uses the principal-power defining sum; LerchPhi
has a different branch convention. EllipticF and EllipticE integrate the
reciprocal square root and square root, respectively.
"""

import mpmath as mp
import pytest
import sympy_bela.sympy as s


@pytest.mark.parametrize("values", [("x", "y", "z"), ("z", "x", "y")])
def test_target_function_and_argument_order(values):
    args = s.symbols(" ".join(values))
    assert (
        s.mathematica_code(s.lerchphi(*args)) == f"HurwitzLerchPhi[{', '.join(values)}]"
    )
    assert (
        s.mathematica_code(s.elliptic_f(*args[:2]))
        == f"EllipticF[{', '.join(values[:2])}]"
    )


def test_nested_matrix_and_user_overrides():
    x, y, z = s.symbols("x y z")
    matrix = s.Matrix([[s.lerchphi(x, y, z), s.elliptic_f(x, y)]])
    assert s.mathematica_code(matrix) == "{{HurwitzLerchPhi[x, y, z], EllipticF[x, y]}}"
    assert (
        s.mathematica_code(
            matrix, user_functions={"lerchphi": "CustomPhi", "elliptic_f": "CustomF"}
        )
        == "{{CustomPhi[x, y, z], CustomF[x, y]}}"
    )
    # Other languages' mappings are not being renamed.
    assert s.maple_code(s.lerchphi(x, y, z)) == "LerchPhi(x, y, z)"


@pytest.mark.parametrize("shift", [s.Rational(-3, 2), s.Rational(-1, 2)])
def test_lerch_negative_shift_requires_principal_power_convention(shift):
    value = s.lerchphi(s.Rational(1, 4), s.Rational(1, 2), shift)
    assert s.mathematica_code(value) == f"HurwitzLerchPhi[1/4, 1/2, {shift}]"
    with mp.workdps(40):
        a = mp.mpf(int(shift.p)) / int(shift.q)
        # 100 terms suffice: the geometric tail is far below 1e-40.
        expected = sum(
            mp.mpf(1) / 4**k * mp.power(k + a, -mp.mpf(1) / 2) for k in range(100)
        )
        wrong_branch = sum(
            mp.mpf(1) / 4**k * mp.power((k + a) ** 2, -mp.mpf(1) / 4)
            for k in range(100)
        )
        real, imag = value.evalf(35).as_real_imag()
        actual = mp.mpc(str(real), str(imag))
        assert mp.almosteq(actual, expected, rel_eps=mp.mpf("1e-30"))
        assert abs(actual - wrong_branch) > mp.mpf("0.1")


@pytest.mark.parametrize("amplitude", [s.Rational(1, 3), s.Rational(2, 3)])
@pytest.mark.parametrize("parameter", [s.Rational(1, 4), s.Rational(1, 2)])
def test_first_kind_is_not_second_kind(amplitude, parameter):
    value = s.elliptic_f(amplitude, parameter)
    assert s.mathematica_code(value) == f"EllipticF[{amplitude}, {parameter}]"
    with mp.workdps(40):
        phi = mp.mpf(int(amplitude.p)) / int(amplitude.q)
        m = mp.mpf(int(parameter.p)) / int(parameter.q)
        expected = mp.quad(lambda t: 1 / mp.sqrt(1 - m * mp.sin(t) ** 2), [0, phi])
        wrong_kind = mp.quad(lambda t: mp.sqrt(1 - m * mp.sin(t) ** 2), [0, phi])
        assert mp.almosteq(
            mp.mpf(str(value.evalf(35))), expected, rel_eps=mp.mpf("1e-30")
        )
        assert abs(expected - wrong_kind) > mp.mpf("0.001")
