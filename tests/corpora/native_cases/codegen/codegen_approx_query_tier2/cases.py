"""Stateless predicates: self is deliberately unused, including on the C ABI."""

from _native_case_types import E

CASES = [
    (name + ".query", [None, E(expr)], {})
    for name in ("SumApprox", "SeriesApprox")
    for expr in (
        "x+y",
        "x*y",
        "sin(x)",
        "sin(x+y)",
        "gamma(x)",
        "f(x)",
        "atan2(x,y)",
        "0",
    )
]
CASES += [
    (name + ".query", [None, value], {})
    for name in ("SumApprox", "SeriesApprox")
    for value in (None, 0, True)
]
