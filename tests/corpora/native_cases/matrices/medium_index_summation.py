"""Indexed sums converted to matrix products, transposes and traces."""

from _native_case_types import E

A = "MatrixSymbol('A', 3, 3)"
B = "MatrixSymbol('B', 3, 3)"
a = f"{A}[i,j]"
b = f"{B}[j,k]"
product = f"Sum({a}*{b},(j,0,2))"
trace = f"Sum({A}[i,i],(i,0,2))"
CASES = [
    ("MatrixExpr.from_index_summation", [E(expr)], kwargs)
    for expr, kwargs in [
        (a, {}),
        (a, {"first_index": E("j")}),
        (a, {"first_index": E("i"), "last_index": E("j")}),
        (a, {"last_index": E("j")}),
        (product, {}),
        (product, {"first_index": E("k")}),
        (product, {"first_index": E("i"), "last_index": E("k")}),
        (product, {"first_index": E("k"), "last_index": E("i")}),
        (trace, {}),
        (f"2*{product}", {}),
        (f"{product}+{a}", {}),
        ("1", {}),
        ("x", {}),
        (a, {"dimensions": {E("i"): 3, E("j"): 3}}),
        (a, {"dimensions": "unused"}),
        (a, {"first_index": E("q")}),
    ]
]
