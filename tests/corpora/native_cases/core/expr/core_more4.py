"""Further core wrappers and the summation zeta recognizer."""

from _native_case_types import E

CASES = [
    ("One.factors", [], {}),
    ("One.factors", [], {"visual": True}),
    ("Rational.factors", [E("Integer(12)")], {"visual": True}),
    ("Equality.integrate", [E("Eq(x,x**2,evaluate=False)"), (E("x"), 0, 2)], {}),
    ("Rational.factors", [E("Rational(12,35)")], {}),
    ("Rational.factors", [E("Rational(12,35)")], {"visual": True}),
    (
        "Sum.eval_zeta_function",
        [E("Sum(1/(x+1)**2,(x,1,oo))"), E("1/(x+1)**2"), (E("x"), E("1"), E("oo"))],
        {},
    ),
    (
        "Sum.eval_zeta_function",
        [E("Sum(x,(x,1,3))"), E("x"), (E("x"), E("1"), E("3"))],
        {},
    ),
]
