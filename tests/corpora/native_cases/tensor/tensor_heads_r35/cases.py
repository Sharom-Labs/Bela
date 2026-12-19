"""Tensor-head name grammar and canonical constructors through both adapters."""

from _native_case_types import ST, C, E, T

L = ST("tensor.tensor.TensorIndexType", E("L"), E("L"), 3)
S = ST("TensorSymmetry.fully_symmetric", C("TensorSymmetry"), 2)
CASES = []
for names in ("A", "A B", "A,B", "A:3", "A:0", "a:c", "", "A,"):
    for types in ([], [L], [L, L]):
        CASES.append(("tensor_heads", [T(names), types], {}))
for names in (None, False, 1, [], ()):
    CASES.append(("tensor_heads", [names, []], {}))
CASES.extend(
    [
        ("tensor_heads", [T("A B"), [L, L], S], {}),
        ("tensor_heads", [T("A B"), [L], None, 1], {}),
        ("tensor_heads", [T("A:0"), None], {}),
        ("tensor_heads", [], {}),
        ("tensor_heads", [T("A")], {}),
        ("tensor_heads", [T("A"), [], None, 0, None], {}),
        ("tensor_heads", [T("A"), []], {"bad": 1}),
        ("tensor_heads", [], {"s": T("A"), "index_types": []}),
    ]
)
