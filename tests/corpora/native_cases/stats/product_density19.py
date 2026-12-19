"""Explicit finite-space composition, over complete existing stats owners."""

from _native_case_types import ST, E

X, Y = E("x"), E("y")
A = ST("stats.frv.SingleFinitePSpace", X, ST("stats.frv_types.DieDistribution", 2))
B = ST("stats.frv.SingleFinitePSpace", Y, ST("stats.frv_types.DieDistribution", 3))
P = ST("stats.frv.ProductFinitePSpace", A, B)
ELEMENT = ST("expr.FiniteSet", E("(x, 1)"), E("(y, 2)"))
MISSING = ST("expr.FiniteSet", E("(x, 10)"), E("(y, 2)"))
CASES = [
    ("ProductFinitePSpace.compute_density", [P, E("x+y")], {}),
    ("ProductFinitePSpace.compute_density", [P, E("x*y")], {}),
    ("ProductFinitePSpace.compute_density", [P, E("1")], {}),
    ("FinitePSpace.prob_of", [P, ELEMENT], {}),
    ("FinitePSpace.prob_of", [P, MISSING], {}),
    ("FinitePSpace.prob_of", [A, ST("expr.FiniteSet", E("(x, 1)"))], {}),
    ("FinitePSpace.prob_of", [A, E("999")], {}),
]
