"""Constant and Taylor class-method specializations."""

from _native_case_types import E

CASES = [
    ("Symbol.as_set", [E("x")], {}),
    ("Pow.taylor_term", [E("exp(x)"), 3, E("x")], {}),
    ("Pow.taylor_term", [E("exp(x)"), 3, E("x"), E("x**2/2")], {}),
    ("Pow.taylor_term", [E("exp(x)"), 3, E("x"), None], {}),
    ("Pow.taylor_term", [E("(1+x)**3"), 2, E("x")], {}),
    ("Pow.taylor_term", [E("exp(x)"), -1, None], {}),
    ("Pow.taylor_term", [E("exp(x)"), 0, None], {}),
]
