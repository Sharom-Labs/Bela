"""RV rewriting and probability-space independence/reduction helpers."""

from _native_case_types import ST, E, T

n = ST("Normal", T("nn"), 0, 1)
same = ST("Normal", T("nn"), 1, 2)
m = ST("Normal", T("mm"), 0, 1)
outer = ST("Normal", T("outer"), n, 1)
add = ST("expr.Add", n, m)
CASES = [
    ("pspace_independent", [n, m], {}),
    ("pspace_independent", [n, n], {}),
    ("pspace_independent", [n, same], {}),
    ("pspace_independent", [n, 3], {}),
    ("rv_subs", [add], {}),
    ("rv_subs", [add, [n]], {}),
    ("rv_subs", [add, []], {}),
    ("rv_subs", [3], {}),
    ("rv_subs", [T("unchanged"), []], {}),
    ("rv_subs", [add, [E("z")]], {}),
    ("rv_subs", [ST("expr.Add", outer, n), [n, outer]], {}),
]
for condition in (
    E("x > 0"),
    E("And(x > 0, x < 1)"),
    E("Or(x < 0, x > 1)"),
    ST("expr.Eq", 1, 1),
    E("x"),
    False,
):
    CASES.append(("reduce_rational_inequalities_wrap", [condition, E("x")], {}))
