"""Tensor matching, symmetric forms, wildcard indices and prior mappings."""

from _native_case_types import ST, C, E


def node(name, *args):
    return ST("tensor.tensor." + name, *args)


L = node("TensorIndexType", E("L"), E("L"), 3)
i = node("TensorIndex", E("i"), L)
j = node("TensorIndex", E("j"), L)
w = node("WildTensorIndex", E("w"), L)
symmetry = ST("TensorSymmetry.fully_symmetric", C("TensorSymmetry"), 2)
A = node("TensorHead", E("A"), [L, L], symmetry)
B = node("TensorHead", E("B"), [L, L])
a = node("Tensor", A, [i, j])
query = node("Tensor", A, [w, j])
CASES = []
for name in ("Tensor.matches", "Tensor._matches"):
    for pattern in (a, query):
        for target in (a, node("Tensor", A, [j, i]), node("Tensor", B, [i, j]), E("x")):
            for previous in (None, {E("x"): 7}):
                CASES.append((name, [pattern, target, previous], {}))
CASES.extend(
    [
        ("Tensor.matches", [], {}),
        ("Tensor.matches", [a], {}),
        ("Tensor.matches", [a, a], {"bad": 1}),
    ]
)
negative_w = node("WildTensorIndex", E("w"), L, False)
for name in ("Tensor.matches", "Tensor._matches"):
    for prior in (i, j):
        negative = node("TensorIndex", prior.args[0], L, False)
        CASES.append((name, [query, a, {negative_w: negative}], {}))
