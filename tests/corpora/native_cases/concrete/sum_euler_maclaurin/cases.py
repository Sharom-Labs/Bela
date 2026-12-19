"""Euler–Maclaurin exact sums, tails, reversed bounds and coercions."""

from _native_case_types import E, T

CASES = [
    ("Sum.euler_maclaurin", [E(expression)], options)
    for expression, options in (
        ("Sum(k, (k, 2, b))", {}),
        ("Sum(k**2, (k, 1, 5))", {"m": 5}),
        ("Sum(k**2, (k, 1, 5))", {"m": 8}),
        ("Sum(k**3, (k, 1, 10))", {"m": 2, "n": 1}),
        ("Sum(1/k, (k, 2, 5))", {}),
        ("Sum(1/k, (k, 2, 5))", {"m": 1, "n": 2}),
        ("Sum(k, (k, 5, 2))", {}),
        ("Sum(k, (k, 3, 2))", {}),
        ("Sum(k, (k, 1, 5), (j, 1, 3))", {}),
        ("Sum(k, (k, 1, 5))", {"m": T("5"), "n": 0.9}),
        ("Sum(k, (k, 1, 5))", {"m": None}),
        ("Sum(k, (k, 1, 5))", {"n": -2}),
        ("Sum(1/k**2, (k, 10, 20))", {"m": 3, "eps": E("Rational(1,10)")}),
        ("Sum(k, (k, 1, 5))", {"m": -1, "n": 1}),
    )
]

CASES += [
    ("Sum.euler_maclaurin", [E("Sum(1/k, (k, 1, 5))")], {"m": 1, "eps": E("eps")}),
    ("Sum.euler_maclaurin", [E("Sum(k, (k, 1, 5))")], {"m": E("10**30")}),
]
