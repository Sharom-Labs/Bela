"""Source sort-key comparisons and comparator delegation."""

from _native_case_types import DP, R, X

CASES = []
ring = DP("QQ", "x", "y")
for left, right in (
    ("0", "x"),
    ("x", "y"),
    ("x+y", "y+x"),
    ("-x", "x"),
    ("2*x+y", "x+2*y"),
):
    a, b = X(ring, left), X(ring, right)
    for name in ("__lt__", "__le__", "__gt__", "__ge__"):
        CASES.append(("PolyElement." + name, [a, b], {}))
    CASES.append(("PolyElement._cmp", [a, b, R("lambda a, b: a < b")], {}))
