"""Nonclassical formulas using genuine Pauli symbol-subclass inputs."""

from _native_case_types import ST, E

CASES = [
    (
        "evaluate_pauli_product",
        [
            ST(
                "expr.Mul",
                E("I"),
                ST("paulialgebra.Pauli", 1),
                ST("paulialgebra.Pauli", 2),
            )
        ],
        {},
    ),
    ("dot_rot_grad_Ynm", [1, 0, 1, 0, E("theta"), E("phi")], {}),
]
