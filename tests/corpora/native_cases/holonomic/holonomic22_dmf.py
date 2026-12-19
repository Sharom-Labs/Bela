"""DMF differentiation on real old fraction fields, plus non-DMF dispatch."""

from _native_case_types import OB, ST, D, E

FIELD = ST("Domain.old_frac_field", D("QQ"), E("x"))
CASES = [
    ("DMFdiff", [E("x**3"), None], {}),
    ("DMFdiff", [E("sin(x)"), None], {}),
    ("DMFdiff", [3, None], {}),
]
for expression in ["(x+1)/(x-1)", "x**3", "1/(x**2+1)", "0", "7/3"]:
    fraction = ST("Domain.from_sympy", FIELD, E(expression))
    CASES.append(("DMFdiff", [fraction, FIELD], {}))

# Exercise actual DMF owners too, independently of the domain result codec.
for numerator, denominator in [
    ([1, 1], [1, -1]),
    ([1, 0, 0, 0], [1]),
    ([1], [1, 0, 1]),
    ([], [1]),
    ([7], [3]),
]:
    fraction = OB("sympy.polys.polyclasses.DMF", (numerator, denominator), D("QQ"))
    CASES.append(("DMFdiff", [fraction, FIELD], {}))
