"""Index graph queries and non-tensor values, through the same public table."""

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
b = node("Tensor", B, [i])
bj = node("Tensor", B, [j])
bdown = node("Tensor", B, [ni])
CASES = []
for name in ("get_indices", "get_free_indices", "get_dummy_indices"):
    for value in (
        None,
        False,
        0,
        1.5,
        T("x"),
        [],
        {},
        (),
        E("x"),
        a,
        node("TensMul", a, bj),
        node("TensMul", a, bdown),
        node("TensAdd", a, b),
    ):
        CASES.append((name, [value], {}))
    CASES.extend(
        [
            (name, [], {}),
            (name, [None, None], {}),
            (name, [], {"bad": 1}),
            (name, [], {"t": None}),
        ]
    )
