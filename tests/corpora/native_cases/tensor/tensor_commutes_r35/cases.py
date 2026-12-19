"""Tensor commutation groups, non-tensors, and non-Tensor tensor expressions."""

from _native_case_types import ST, E, T


def node(name, *args):
    return ST("tensor.tensor." + name, *args)


L = node("TensorIndexType", E("L"), E("L"), 3)
i = node("TensorIndex", E("i"), L)
j = node("TensorIndex", E("j"), L)
heads = [node("TensorHead", E("A" + str(k)), [L], None, k) for k in range(3)]
tensors = [node("Tensor", head, [i]) for head in heads]
CASES = [("Tensor.commutes_with", [a, b], {}) for a in tensors for b in tensors]
CASES.extend(
    ("Tensor.commutes_with", [tensors[0], value], {})
    for value in [
        None,
        False,
        0,
        1.5,
        T("tensor"),
        [],
        {},
        E("x"),
        node("TensMul", tensors[0], node("Tensor", heads[0], [j])),
    ]
)
CASES.extend(
    [
        ("Tensor.commutes_with", [], {}),
        ("Tensor.commutes_with", [tensors[0]], {}),
        ("Tensor.commutes_with", [], {"self": tensors[0], "other": tensors[1]}),
    ]
)
