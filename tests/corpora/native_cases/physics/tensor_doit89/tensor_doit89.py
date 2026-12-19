"""Real quantum tensor products and recursive factors, not record stand-ins."""

from _native_case_types import MM, RO, ST, E, M

A = ST("quantum.Operator", E("A"))
B = ST("quantum.Operator", E("B"))
TP = ST("quantum.TensorProduct", A, B)
CASES = [
    ("TensorProduct.doit", [TP], {}),
    ("TensorProduct.doit", [TP], {"deep": False}),
    ("TensorProduct.doit", [TP], {"unrecognized": True}),
    ("TensorProduct.doit", [ST("quantum.TensorProduct", TP, A)], {}),
    ("TensorProduct.doit", [], {}),
    ("TensorProduct.doit", [TP, 1], {}),
    # Secondary unbound-method protocol receivers exercise matrix-returning
    # factors. The leading cases above use actual TensorProduct instances.
    ("TensorProduct.doit", [RO("lark.tree.Meta", args=(M("[[1, 2]]"),))], {}),
    (
        "TensorProduct.doit",
        [RO("lark.tree.Meta", args=(MM("[[1, 2]]"), MM("[[3], [4]]")))],
        {},
    ),
    (
        "TensorProduct.doit",
        [RO("lark.tree.Meta", args=(M("[[1, 2]]"), MM("[[3], [4]]")))],
        {"deep": False},
    ),
    ("TensorProduct.doit", [RO("lark.tree.Meta", args=(MM("[[1]]"), E("2")))], {}),
    ("TensorProduct.doit", [RO("lark.tree.Meta", args=())], {}),
]
