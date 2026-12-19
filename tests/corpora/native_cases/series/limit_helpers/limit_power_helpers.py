"""Limit's public power heuristic over actual unevaluated limit receivers."""

from _native_case_types import E

CASES = [
    ("Limit.pow_heuristics", [E("Limit(1,x,oo)"), E("(1+1/x)**x")], {}),
    ("Limit.pow_heuristics", [E("Limit(1,x,oo)"), E("2**x")], {}),
    ("Limit.pow_heuristics", [E("Limit(1,x,oo)"), E("(-x)**x")], {}),
    ("Limit.pow_heuristics", [E("Limit(1,x,oo)"), E("x**2")], {}),
    ("Limit.pow_heuristics", [E("Limit(1,x,oo)"), E("x")], {}),
]
