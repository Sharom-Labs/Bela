"""Handmade RV construction, including exact nominal defaults."""

from _native_case_types import E

CASES = [
    ("ContinuousRV", [E("x"), E("exp(-x**2)/sqrt(pi)")], {}),
    ("ContinuousRV", [E("x"), E("exp(-x)"), E("Interval(0, oo)")], {}),
    ("ContinuousRV", [E("x"), E("2*x"), E("Interval(0, 1)")], {"check": True}),
    ("DiscreteRV", [E("x"), E("2**(-x)")], {}),
    ("DiscreteRV", [E("x"), E("1/2"), E("FiniteSet(1, 2)")], {}),
    ("DiscreteRV", [E("x"), E("2**(-x)"), E("Range(1, oo)")], {"check": True}),
]
