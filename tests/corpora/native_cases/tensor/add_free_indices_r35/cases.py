"""Free indices of genuine sums, including fully contracted scalar sums."""

from _native_case_types import ST, E


def node(name, *args):
    return ST("tensor.tensor." + name, *args)


L = node("TensorIndexType", E("L"), E("L"), 3)
i = node("TensorIndex", E("i"), L)
j = node("TensorIndex", E("j"), L)
ni = node("TensorIndex", E("i"), L, False)
nj = node("TensorIndex", E("j"), L, False)
A, B, C = [node("TensorHead", E(n), [L]) for n in ("A", "B", "C")]
a, b, c = node("Tensor", A, [i]), node("Tensor", B, [i]), node("Tensor", C, [i])
scalar1 = node("TensMul", a, node("Tensor", B, [ni]))
scalar2 = node("TensMul", node("Tensor", C, [j]), node("Tensor", B, [nj]))
values = [
    node("TensAdd", a, b),
    node("TensAdd", a, b, c),
    node("TensAdd", scalar1, scalar2),
]
CASES = [("TensAdd.get_free_indices", [value], {}) for value in values]
CASES.extend(
    [
        ("TensAdd.get_free_indices", [], {}),
        ("TensAdd.get_free_indices", [values[0], None], {}),
        ("TensAdd.get_free_indices", [values[0]], {"bad": 1}),
    ]
)
