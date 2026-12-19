"""Abstract tensor structural shapes, with checked real constructors."""

from _native_case_types import ST, C, E, T

from _native_cases_data.tensor.tensor5.cases import B, L, a, b, g, i, j, ni, node, product, sum_, tr

k = node("TensorIndex", E("k"), L)
l = node("TensorIndex", E("l"), L)
CASES = [
    ("TensAdd.get_indices", [sum_], {}),
    ("TensMul.sorted_components", [node("TensMul", node("Tensor", B, [j]), a)], {}),
    ("Tensor.doit", [a], {}),
    ("Tensor.doit", [node("Tensor", g, [i, ni])], {"deep": False}),
    ("PartialDerivative.doit", [ST("tensor.toperators.PartialDerivative", a, a)], {}),
]
for owner, value in [("Tensor", a), ("TensMul", product), ("TensAdd", sum_)]:
    for other in (value, b, 0, 1, T("x"), None, []):
        CASES.append((owner + ".equals", [value, other], {}))
for value in (a, product, sum_, E("x"), T("not an expression"), None):
    CASES.append(("canon_bp", [value], {}))
CASES.extend(
    [
        ("contract_metric", [tr, g], {}),
        ("contract_metric", [E("x"), g], {}),
        ("contract_metric", [T("not an expression"), None], {}),
        ("tensor_mul", [a, node("Tensor", B, [ni])], {}),
        ("tensor_mul", [], {}),
    ]
)
R = node(
    "TensorHead",
    E("R"),
    [L, L, L, L],
    ST("TensorSymmetry.riemann", C("TensorSymmetry")),
)
r = node("Tensor", R, [i, j, k, l])
CASES.extend([("riemann_cyclic", [r], {}), ("riemann_cyclic_replace", [r], {})])
