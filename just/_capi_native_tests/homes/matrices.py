HOMES = {}
MODULE_OPS = {"matrices.utilities.dotprodsimp": "matrices.utilities"}

HOMES["slice_of_slice"] = "matrices.expressions.slice"

HOMES.update(
    dict.fromkeys(
        [
            "bc_matadd",
            "bc_block_plus_ident",
            "bc_dist",
            "bc_matmul",
            "bc_transpose",
            "bc_inverse",
            "bc_unpack",
            "deblock",
            "reblock_2x2",
            "blockcut",
            "bounds",
            "blockinverse_1x1",
            "blockinverse_2x2",
        ],
        "matrices.expressions.blockmatrix",
    )
)

HOMES.update(
    dict.fromkeys(
        [
            "distribute_monom",
            "any_zeros",
            "remove_ids",
            "factor_in_front",
            "combine_one_matrices",
            "combine_powers",
            "combine_permutations",
            "only_squares",
        ],
        "matrices.expressions.matmul",
    )
)

HOMES.update(
    dict.fromkeys(["lu", "qr", "eig", "svd"], "matrices.expressions.factorizations")
)

HOMES.update(
    dict.fromkeys(["combine_kronecker", "validate"], "matrices.expressions.kronecker")
)

HOMES.update(dict.fromkeys(["diagonalize_vector"], "matrices.expressions.diagonal"))

HOMES.update(dict.fromkeys(["per"], "matrices.expressions.determinant"))

MODULE_OPS["matmul.merge_explicit"] = "matrices.expressions.matmul"

MODULE_OPS["matadd.merge_explicit"] = "matrices.expressions.matadd"

MODULE_OPS["matadd.combine"] = "matrices.expressions.matadd"

MODULE_OPS["hadamard.canonicalize"] = "matrices.expressions.hadamard"

HOMES["refine_Determinant"] = "matrices.expressions.determinant"

HOMES["refine_Inverse"] = "matrices.expressions.inverse"

HOMES["refine_Transpose"] = "matrices.expressions.transpose"

HOMES["refine_MatMul"] = "matrices.expressions.matmul"
