"""#28189: a finite complex residue must not disappear; no log-form retarget."""

import sympy as ref
import sympy_bela.sympy as s
from core_adoption_expectations import load_adoptions
from mpmath.ctx_mp import MPContext
from sympy_bela.sympy.integrals.rationaltools import ratint


def test_original_finite_fuzz_literal_and_independently_constructed_formula():
    table = load_adoptions("finite_ratint_adoptions.json")
    x = ref.Symbol("x")
    for item in table.values():
        expected = eval(item["expression"], {**vars(ref), "x": x})
        assert ref.srepr(expected) == item["expected"]
        c, a = ref.asec(ref.Rational(1, 2)), ref.Float("1.0", 30)
        try:
            old = ref.srepr(ref.integrate(c * (1 / x - a), x))
        except ZeroDivisionError:
            old = "ERR ZeroDivisionError"
        assert old == item["old"]
        nx = s.Symbol("x")
        actual = s.integrate(
            s.asec(s.Rational(1, 2)) * (1 / nx - s.Float("1.0", 30)), nx
        )
        assert s.srepr(actual) == item["expected"]


def test_direct_ratint_preserves_the_entire_exact_logarithmic_residue():
    x = s.Symbol("x")
    c, a = s.asec(s.Rational(1, 2)), s.Float("1.0", 30)
    actual = ratint(c * (1 / x - a), x)
    expected = c * s.log(x) - a * c * x
    assert actual == expected
    assert s.cancel(s.diff(actual, x) - c * (1 / x - a)) == 0
    # A 1.14 counterexample, not just comparison against a new native value.
    rx = ref.Symbol("x")
    rc, ra = ref.asec(ref.Rational(1, 2)), ref.Float("1.0", 30)
    from sympy.integrals.rationaltools import ratint as old_ratint

    old = old_ratint(rc * (1 / rx - ra), rx)
    assert old == -ra * rc * rx
    assert ref.simplify(ref.diff(old, rx) - rc * (1 / rx - ra)) == -rc / rx


def test_default_integration_residue_has_the_existing_53_bit_rounding_certificate():
    # Horowitz-Ostrogradsky calls solve(), whose existing nfloat(15)
    # restoration rounds numeric constants to 53 bits. Subsequent promotion
    # to 103-bit Float metadata does NOT restore 30 accurate decimal digits.
    mp = MPContext()
    mp.dps = 80
    exact_imaginary = mp.log(2 + mp.sqrt(3))
    x = s.Symbol("x")
    c, a = s.asec(s.Rational(1, 2)), s.Float("1.0", 30)
    primitive = s.integrate(c * (1 / x - a), x)
    coefficient = primitive.coeff(s.log(x)) / s.I
    rounded = mp.mpf(str(coefficient.evalf(70)))
    half_ulp = mp.mpf(2) ** -53  # exact constant lies strictly between 1 and 2
    assert abs(rounded - exact_imaginary) < half_ulp
    assert primitive == -a * c * x + s.I * coefficient * s.log(x)
    for value in [s.Rational(1, 4), s.Rational(3, 2), s.Integer(3)]:
        # Differentiation is valid on x>0, away from log's branch and pole.
        residual = (s.diff(primitive, x) - c * (1 / x - a)).subs(x, value)
        real, imaginary = residual.evalf(65).as_real_imag()
        assert real == 0
        actual_error = abs(mp.mpf(str(imaginary)))
        point = mp.mpf(str(value.evalf(65)))
        assert actual_error < half_ulp / point
