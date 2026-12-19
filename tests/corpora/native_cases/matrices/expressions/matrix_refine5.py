"""Standalone matrix refinement helpers (no recursive argument refinement)."""

from _native_case_types import E

A = "MatrixSymbol('A', 2, 2)"
CASES = [
    (name, [E(expr), E(assumptions)], {})
    for name, expr, assumptions in [
        ("refine_Determinant", f"Determinant({A})", "True"),
        ("refine_Determinant", f"Determinant({A})", f"Q.orthogonal({A})"),
        ("refine_Determinant", f"Determinant({A})", f"Q.singular({A})"),
        ("refine_Determinant", f"Determinant({A})", f"Q.unit_triangular({A})"),
        (
            "refine_Determinant",
            f"Determinant({A})",
            f"Q.orthogonal({A}) & Q.singular({A})",
        ),
        ("refine_Inverse", f"Inverse({A})", "True"),
        ("refine_Inverse", f"Inverse({A})", f"Q.orthogonal(Inverse({A}))"),
        ("refine_Inverse", f"Inverse({A})", f"Q.unitary(Inverse({A}))"),
        ("refine_Inverse", f"Inverse({A})", f"Q.singular(Inverse({A}))"),
        ("refine_Transpose", f"Transpose({A})", "True"),
        ("refine_Transpose", f"Transpose({A})", f"Q.symmetric(Transpose({A}))"),
        ("refine_MatMul", f"MatMul({A}, Transpose({A}))", "True"),
        ("refine_MatMul", f"MatMul(2, {A}, Transpose({A}))", f"Q.orthogonal({A})"),
        ("refine_MatMul", f"MatMul({A}, conjugate({A}))", f"Q.unitary({A})"),
        ("refine_MatMul", "x", "True"),
        ("refine_Determinant", "x", "True"),
        ("refine_Inverse", A, "True"),
        ("refine_Transpose", "sin(x)", "True"),
    ]
]
