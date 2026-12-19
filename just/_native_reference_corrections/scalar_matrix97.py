"""0*I is scalar; a 0/0 trace quotient is not a negative scalar test."""

CORRECTIONS = {
    (
        "is_scalar_nonsparse_matrix",
        "[(ST('quantum.UGate', (0,), ST('zeros', 2)),), 1, False]",
        "{}",
    ): (
        "False",
        "True",
        "docs/known-differences/zero-quantum-matrix-is-scalar.md",
    ),
}
