"""Real checked abstract-tensor fixtures for both adapters."""

from _native_case_types import ST, C, E


def node(name, *args):
    return ST("tensor.tensor." + name, *args)


L = node("TensorIndexType", E("L"), E("L"), 3)
i = node("TensorIndex", E("i"), L)
j = node("TensorIndex", E("j"), L)
ni = node("TensorIndex", E("i"), L, False)
jdown = node("TensorIndex", E("j"), L, False)
A = node("TensorHead", E("A"), [L])
B = node("TensorHead", E("B"), [L])
g = node("TensorHead", E("g"), [L, L])
a = node("Tensor", A, [i])
b = node("Tensor", B, [i])
bdown = node("Tensor", B, [ni])
product = node("TensMul", a, bdown)
sum_ = node("TensAdd", a, b)
CASES = []
for owner, value in [("Tensor", a), ("TensMul", product), ("TensAdd", sum_)]:
    CASES.append((owner + ".canon_bp", [value], {}))
    CASES.append((owner + ".substitute_indices", [value, (i, j)], {}))
    CASES.append((owner + ".substitute_indices", [value], {}))
    for malformed in ((i,), (i, i, i), 3):
        CASES.append((owner + ".substitute_indices", [value, malformed], {}))
    CASES.append((owner + ".contract_metric", [value, g], {}))
    CASES.append((owner + ".contract_delta", [value, g], {}))
# Nontrivial metric/delta contraction, not merely absent-head no-ops.
tr = node("Tensor", g, [i, ni])
for method in ("contract_metric", "contract_delta"):
    CASES.append(("Tensor." + method, [tr, g], {}))
CASES.append(("TensMul.split", [product], {}))
for rank in (0, 1, 2, -2):
    CASES.append(("TensorSymmetry.fully_symmetric", [C("TensorSymmetry"), rank], {}))
for rank in (0, 1, 3):
    CASES.append(("TensorSymmetry.no_symmetry", [C("TensorSymmetry"), rank], {}))
CASES.append(("TensorSymmetry.riemann", [C("TensorSymmetry")], {}))
for ranks in ([], [2, -2], [1, 1, 1], [0, 2]):
    CASES.append(("TensorSymmetry.direct_product", [C("TensorSymmetry"), *ranks], {}))
