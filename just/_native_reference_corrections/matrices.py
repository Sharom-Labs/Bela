"""Reviewed native reference corrections: matrices. Pure-moved from the shared ledger."""

CORRECTIONS = {}

# An orthogonal matrix may be a reflection; a complex unitary inverse
# is the adjoint, not the entrywise conjugate.
_a = "MatrixSymbol('A', 2, 2)"
_evidence = "docs/known-differences/matrix-assumptions-ignore-shape-and-adjoint.md"
CORRECTIONS.update(
    {
        (
            "refine_Determinant",
            repr([f"Determinant({_a})", f"Q.orthogonal({_a})"]),
            "{}",
        ): ("1", "Determinant(A)", _evidence),
        (
            "refine_Inverse",
            repr([f"Inverse({_a})", f"Q.unitary(Inverse({_a}))"]),
            "{}",
        ): ("Adjoint(A.T)", "Adjoint(A)", _evidence),
    }
)

CORRECTIONS.update(
    {
        # Spectral coefficients retain their actual public EX domain (#30321).
        # Only the domain display differs; the polynomial slots must match 1.14.
        ("MatrixBase.charpoly", "['((0, 0), (1, -oo))']", "{}"): (
            "PurePoly(lambda**2 + oo*lambda, lambda, domain='ZZ[-oo]')",
            "PurePoly(lambda**2 + oo*lambda, lambda, domain='EX')",
            "docs/known-differences.md#adopted-master-corrections-nonfinite-coefficient-domains",
        ),
    }
)

CORRECTIONS.update(
    {
        ("MatrixBase.charpoly", "['((0, -1, 2), (0, 0, 1), (1, nan, 0))']", "{}"): (
            "PurePoly(lambda**3 + nan*lambda + 1, lambda, domain='ZZ[nan]')",
            "PurePoly(lambda**3 + nan*lambda + 1, lambda, domain='EX')",
            "docs/known-differences.md#adopted-master-corrections-nonfinite-coefficient-domains",
        ),
    }
)

CORRECTIONS.update(
    {
        (
            "combine_kronecker",
            "[\"KroneckerProduct(MatrixSymbol('A', 2, 2), MatrixSymbol('B', 2, 2)) + KroneckerProduct(MatrixSymbol('A', 2, 2), MatrixSymbol('C', 2, 2))\"]",
            "{}",
        ): (
            "2*(KroneckerProduct(A, B + C))",
            "KroneckerProduct(A, B + C)",
            "docs/known-differences.md#adopted-master-corrections-kronecker-sum-linearity",
        ),
    }
)
