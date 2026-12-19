"""Element index queries after fixing a subset of tensor indices."""

from _native_case_types import ST, E


def node(name, *args):
    return ST("tensor.tensor." + name, *args)


L = node("TensorIndexType", E("L"), E("L"), 3)
i = node("TensorIndex", E("i"), L)
j = node("TensorIndex", E("j"), L)
head = node("TensorHead", E("A"), [L, L])
tensor = node("Tensor", head, [i, j])
CASES = [
    ("TensorElement.get_indices", [node("TensorElement", tensor, mapping)], {})
    for mapping in ({}, {i: 0}, {j: 1}, {i: 2, j: 0})
]
CASES.extend(
    [
        ("TensorElement.get_indices", [], {}),
        ("TensorElement.get_indices", [node("TensorElement", tensor, {i: 0}), 1], {}),
    ]
)
