"""#28624: original fuzz1899, acos at a regular shifted point."""

from fractions import Fraction

import sympy_bela.sympy as s


def test_original_acos_shifted_series_without_invalid_prime_cache_write():
    x = s.Symbol("x")
    a = 18446744073709551618
    n = 340282366920938463537161583726606417923
    assert n == a * a - 1
    assert a - 1 == 274177 * 67280421310721
    # Literal pinned-master coefficients, not a simplified replacement of
    # the original output. Independently certify them in Q(sqrt(n)) below.
    b1 = 6277101735386680765877483624733297197085517273865448849414
    u2 = -115792089237316195473787798891781353971782794490483480028450552368619942051852
    v2 = -6277101735386680765877483624733297197094740645902303625223
    b2 = 78804012392788958475821769062389069600956089751291506561829747106958490038847351867167838990256581743207139560652863
    c2 = 4271974071841820167105885197085428138153888476776451435057281307022281011007333669418576755294244
    # acos(a+h) = i*acosh(a) + i*h/sqrt(n)
    #             - i*a*h**2/(2*n**(3/2)) + O(h**3).
    # Cross multiplication in Q[sqrt(n)] verifies each coefficient exactly,
    # without asking the engine under test to simplify its own answer.
    assert b1 == a * n
    assert Fraction(-a * c2, 2 * n) == u2
    assert Fraction(-a * b2, 2 * n * n) == v2
    expected = (
        f"I*log({a} + sqrt({n})) + "
        f"I*({n} + {a}*sqrt({n}))*(x - 1)/({b1} + {n}*sqrt({n})) + "
        f"I*({u2} - {-v2}*sqrt({n}))*(x - 1)**2/"
        f"({b2} + {c2}*sqrt({n})) + O((x - 1)**3, (x, 1))"
    )
    s.factor_cache.cache_clear()
    # Preserve actual original descriptor, unknown, expansion point and order.
    actual = s.series(s.acos(x + s.Integer(18446744073709551617)), x, 1, 3)
    assert str(actual) == expected
    assert actual.getO() == s.Order((x - 1) ** 3, (x, 1))
    assert actual.removeO().subs(x, 1) == s.I * s.log(a + s.sqrt(n))
