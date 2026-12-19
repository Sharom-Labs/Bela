"""Leaf explicit forms, array views and indexed conformance."""

from _native_case_types import E, T

from _native_cases_data.tensor.array_expr5.cases import node

CASES = []
for shape in [(2, 3), (0,), (), (E("n"), 2)]:
    CASES.append(("ArraySymbol.as_explicit", [node("ArraySymbol", E("X"), shape)], {}))
for cls in ("OneArray", "ZeroArray"):
    for shape in [(2, 3), (0,), (E("n"), 2)]:
        CASES.append((cls + ".as_explicit", [node(cls, *shape)], {}))
for expr in [
    None,
    E("IndexedBase('A')[i, j]"),
    E("IndexedBase('A')[i]*IndexedBase('B')[i]"),
    E("IndexedBase('A')[i]+IndexedBase('B')[j]"),
    E("x"),
    1,
    T("x"),
]:
    CASES.append(("index_methods.get_indices", [expr], {}))
