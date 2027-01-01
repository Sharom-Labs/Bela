"""`equals` of complex numbers with floats is decided by their values.

The proofs for algebraic numbers took minutes on them: the floats are
fractions with numerators of 50 bits.
"""

import sympy_bela.sympy as s

f, g = s.symbols("f g")


def test_a_difference_with_a_complex_value():
    num = s.Float("0.21001") + s.Float("1.2535663410560174") * s.I
    at_zero = num / (-s.Float("1.2535663410560174") * s.I)
    at_one = num / (
        s.Float("1.0357441686512863") * (-1) ** s.Rational(2, 3)
        - s.Float("1.2535663410560174") * s.I
    )
    assert at_one.equals(at_zero) is False
    assert at_one.equals(at_one.expand()) is not False


def test_subs_of_a_float_into_polylog():
    w = -((-1) ** s.Rational(1, 3)) * (-f / g) ** s.Rational(1, 3)
    z = (w - 0.21001) / (w + 1.2535663410560174 * s.I)
    value = s.polylog(2, z).subs(g, 0.9)
    assert value == s.polylog(2, z.subs(g, 0.9))
