"""Exact empty-axis tensor-product witnesses, derived from matrix dimensions."""

CORRECTIONS = {
    ("matrix_tensor_product", "[ST('zeros', 0, 0), ST('eye', 2)]", "{}"): (
        (
            "UnboundLocalError",
            "cannot access local variable 'next' where it is not associated with a value",
        ),
        "Matrix(0, 0, [])",
        "docs/known-differences/quantum-matrix-tensor-product-empty-axes.md",
    ),
    ("matrix_tensor_product", "[ST('zeros', 0, 2), ST('eye', 2)]", "{}"): (
        (
            "UnboundLocalError",
            "cannot access local variable 'next' where it is not associated with a value",
        ),
        "Matrix(0, 4, [])",
        "docs/known-differences/quantum-matrix-tensor-product-empty-axes.md",
    ),
    ("matrix_tensor_product", "[ST('zeros', 2, 0), ST('eye', 2)]", "{}"): (
        ("IndexError", "list index out of range"),
        "Matrix(4, 0, [])",
        "docs/known-differences/quantum-matrix-tensor-product-empty-axes.md",
    ),
}
