"""Module substitution over canonical tensor graphs and ordinary values."""

from _native_case_types import ST, E, T


def node(name, *args):
    return ST("tensor.tensor." + name, *args)


L = node("TensorIndexType", E("L"), E("L"), 3)
i = node("TensorIndex", E("i"), L)
j = node("TensorIndex", E("j"), L)
ni = node("TensorIndex", E("i"), L, False)
A = node("TensorHead", E("A"), [L])
B = node("TensorHead", E("B"), [L])
a = node("Tensor", A, [i])
b = node("Tensor", B, [j])
bdown = node("Tensor", B, [ni])
c = node("Tensor", B, [i])
CASES = []
for value in (None, False, 0, 1.5, T("x"), [], {}, (), E("x")):
    CASES.append(("substitute_indices", [value], {}))
    CASES.append(("substitute_indices", [value, 3, (i,)], {}))
for value in (
    a,
    node("TensMul", a, b),
    node("TensMul", a, bdown),
    node("TensAdd", a, c),
):
    for pairs in ([], [(i, j)], [(i, ni)], [(j, i)], [(i, j), (j, i)]):
        CASES.append(("substitute_indices", [value, *pairs], {}))
for pair in (3, (), (i,), (i, j, ni)):
    CASES.append(("substitute_indices", [a, pair], {}))
CASES.extend(
    [
        ("substitute_indices", [], {}),
        ("substitute_indices", [], {"bad": 1}),
        ("substitute_indices", [], {"t": None}),
        ("substitute_indices", [a], {"index_tuples": []}),
    ]
)
