"""Reviewed native reference corrections: tensor. Pure-moved from the shared ledger."""

CORRECTIONS = {}

CORRECTIONS.update(
    {
        # Existing master #30132 contract: matrix entries are scalar (rank zero).
        # The migration must not regress test_array_axes_master's adopted fix.
        (
            "get_rank",
            repr(["MatrixSymbol('M',2,3)[0,1]"]),
            "{}",
        ): (
            "2",
            "0",
            "docs/known-differences.md#adopted-master-corrections-contraction-axes-and-scalar-matrix-entries",
        ),
    }
)

CORRECTIONS.update(
    {
        (
            "remove_identity_matrices",
            "[ST('tensor.array.expressions.array_expressions.ArrayContraction', ST('tensor.array.expressions.array_expressions.ArrayTensorProduct', 'Identity(2)', ST('tensor.array.expressions.array_expressions.ArraySymbol', 'X', (2, 2))), (1, 2))]",
            "{}",
        ): (
            "(PermuteDims(X, (0 1)), [])",
            "(X, [])",
            "docs/known-differences.md#adopted-master-corrections-identity-removal-bookkeeping",
        ),
    }
)

CORRECTIONS.update(
    {
        (
            "ArrayContraction.flatten_contraction_of_diagonal",
            "[ST('tensor.array.expressions.array_expressions.ArrayContraction', ST('tensor.array.expressions.array_expressions.ArrayDiagonal', ST('tensor.array.expressions.array_expressions.ArrayTensorProduct', ST('tensor.array.expressions.array_expressions.ArraySymbol', 'X', (2, 2)), ST('tensor.array.expressions.array_expressions.ArraySymbol', 'Y', (2, 2))), (0, 2)), (0, 1))]",
            "{}",
        ): (
            (
                "TypeError",
                "ArrayDiagonal._push_indices_down() missing 1 required positional argument: 'rank'",
            ),
            "ArrayDiagonal(ArrayContraction(ArrayTensorProduct(X, Y), (1, 3)), (0, 1))",
            "docs/known-differences.md#contraction-of-an-array-diagonal",
        ),
    }
)

CORRECTIONS.update(
    {
        (
            "ArraySymbol.as_explicit",
            "[ST('tensor.array.expressions.array_expressions.ArraySymbol', 'X', ())]",
            "{}",
        ): (
            ("TypeError", "reduce() of empty iterable with no initial value"),
            "X[]",
            "docs/known-differences.md#existing-explicit-array-scalar-and-mutable-conjugation-edges",
        ),
    }
)

CORRECTIONS.update(
    {
        (
            "ZeroArray.as_explicit",
            "[ST('tensor.array.expressions.array_expressions.ZeroArray', 0)]",
            "{}",
        ): (
            ("ValueError", "if array shape is (0,) there cannot be elements"),
            "ImmutableDenseNDimArray([], (0,))",
            "docs/known-differences.md#existing-explicit-array-scalar-and-mutable-conjugation-edges",
        ),
    }
)
