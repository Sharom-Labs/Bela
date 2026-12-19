"""Deprecated evaluation delegates to the canonical substitution operation."""

from _native_case_types import ST, E


def node(name, *args):
    return ST("tensor.tensor." + name, *args)


L = node("TensorIndexType", E("L"), E("L"), 3)
i = node("TensorIndex", E("i"), L)
j = node("TensorIndex", E("j"), L)
k = node("TensorIndex", E("k"), L)
A = node("TensorHead", E("A"), [L])
B = node("TensorHead", E("B"), [L])
a = node("Tensor", A, [i])
b = node("Tensor", B, [j])
c = node("Tensor", B, [i])
CASES = [
    ("TensExpr.fun_eval", [value, *pairs], {})
    for value in (a, node("TensMul", a, b), node("TensAdd", a, c))
    for pairs in ([], [(i, k)], [(i, j), (j, i)])
]
CASES.extend(
    [
        ("TensExpr.fun_eval", [a, ()], {}),
        ("TensExpr.fun_eval", [a, (i,)], {}),
        ("TensExpr.fun_eval", [], {}),
        ("TensExpr.fun_eval", [a], {"bad": 1}),
    ]
)
