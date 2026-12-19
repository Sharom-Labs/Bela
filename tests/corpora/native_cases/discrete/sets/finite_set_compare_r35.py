"""Hash-order comparison: equal canonical sets and unbound raw operands."""

from _native_case_types import E, T

CASES = []
for value in ("FiniteSet(1)", "FiniteSet(1, 2)", "FiniteSet(-2, 5)", "FiniteSet(x)"):
    CASES.append(("FiniteSet.compare", [E(value), E(value)], {}))
for left, right in (
    (1, 3),
    (-1, 0),
    (E("2**100"), E("-2**100")),
    (1.5, 2),
    (T("left"), T("right")),
    ((1, 2), (3, 4)),
    ([], 1),
    (1, {}),
    (E("FiniteSet(1)"), []),
):
    CASES.append(("FiniteSet.compare", [left, right], {}))
