"""Matrix-expression method shapes and existing canonicalization kernels."""

from _native_case_types import E, M, T

A = "MatrixSymbol('A', 2, 2)"
B = "MatrixSymbol('B', 2, 2)"
C = "MatrixSymbol('C', 2, 2)"
D = "MatrixSymbol('D', 2, 2)"
BLOCK = f"BlockMatrix((({A}, {B}), ({C}, {D})))"
DIAG = f"BlockDiagMatrix({A}, {B})"

CASES = [
    ("bc_matadd", [E(f"MatAdd({BLOCK}, {BLOCK})")], {}),
    ("bc_block_plus_ident", [E(f"MatAdd({BLOCK}, Identity(4))")], {}),
    ("bc_dist", [E(f"MatMul(2, {BLOCK})")], {}),
    ("bc_matmul", [E(f"MatMul({BLOCK}, {BLOCK})")], {}),
    ("bc_transpose", [E(f"Transpose({BLOCK})")], {}),
    ("bc_inverse", [E(f"Inverse({BLOCK})")], {}),
    ("bc_unpack", [E(f"BlockMatrix((({A},),))")], {}),
    ("deblock", [E(f"BlockMatrix((({BLOCK}, {BLOCK}), ({BLOCK}, {BLOCK})))")], {}),
    (
        "reblock_2x2",
        [E(f"BlockMatrix((({A}, {B}, {C}), ({B}, {A}, {D}), ({C}, {D}, {A})))")],
        {},
    ),
    ("blockinverse_1x1", [E(f"Inverse(BlockMatrix((({A},),)))")], {}),
    ("blockinverse_2x2", [E(f"Inverse({BLOCK})")], {}),
    ("distribute_monom", [E(f"MatMul(2, MatAdd({A}, {B}))")], {}),
    ("any_zeros", [E(f"MatMul({A}, ZeroMatrix(2, 2))")], {}),
    ("remove_ids", [E(f"MatMul(Identity(2), {A})")], {}),
    ("factor_in_front", [E(f"MatMul({A}, 2, {B})")], {}),
    ("combine_one_matrices", [E("MatMul(OneMatrix(2, 3), OneMatrix(3, 4))")], {}),
    ("combine_powers", [E(f"MatMul({A}, {A}, MatPow({A}, 2))")], {}),
    (
        "matmul.merge_explicit",
        [
            E(
                "MatMul(ImmutableMatrix(((1, 2), (3, 4))), ImmutableMatrix(((0, 1), (1, 0))))"
            )
        ],
        {},
    ),
    ("combine_permutations", [E(f"MatMul(Identity(2), {A})")], {}),
    (
        "combine_kronecker",
        [E(f"KroneckerProduct({A}, {B}) + KroneckerProduct({A}, {C})")],
        {},
    ),
    ("diagonalize_vector", [M("((1,), (2,), (3,))")], {}),
    ("per", [M("((1, 2), (3, 4))")], {}),
    ("per", [M("((1, 2, 3), (4, 5, 6))")], {}),
    ("BlockMatrix.transpose", [E(BLOCK)], {}),
    ("BlockMatrix.LDUdecomposition", [E(BLOCK)], {}),
    ("BlockMatrix.UDLdecomposition", [E(BLOCK)], {}),
    ("BlockMatrix.LUdecomposition", [E(BLOCK)], {}),
    ("MatMul.as_coeff_matrices", [E(f"MatMul(2, {A}, {B})")], {}),
    ("MatMul.as_coeff_mmul", [E(f"MatMul(2, {A}, {B})")], {}),
    ("MatrixExpr.as_coeff_mmul", [E(A)], {}),
    ("MatrixExpr.as_mutable", [E("Identity(2)")], {}),
    ("MatrixExpr.as_mutable", [E(A)], {}),
    (
        "MatAdd.could_extract_minus_sign",
        [E(f"MatAdd(MatMul(-1, {A}), MatMul(-1, {B}))")],
        {},
    ),
    ("MatAdd.could_extract_minus_sign", [E(f"MatAdd({A}, {B})")], {}),
    ("BlockMatrix.schur", [E(BLOCK)], {}),
    ("BlockMatrix.schur", [E(BLOCK)], {"mat": T("D")}),
    ("BlockMatrix.schur", [E(BLOCK)], {"mat": T("B"), "generalized": True}),
    ("BlockMatrix.schur", [E(BLOCK)], {"mat": T("X")}),
    ("BlockMatrix.structurally_equal", [E(BLOCK), E(BLOCK)], {}),
    ("BlockMatrix.structurally_equal", [E(BLOCK), E(DIAG)], {}),
    ("BlockMatrix.structurally_equal", [E(BLOCK), E(A)], {}),
    ("MatrixExpr.valid_index", [E(A), 0, 1], {}),
    ("MatrixExpr.valid_index", [E(A), -1, 2], {}),
    ("MatrixExpr.valid_index", [E(A), E("i"), E("j")], {}),
    ("MatrixExpr.as_real_imag", [E(A)], {}),
    ("MatrixExpr.as_real_imag", [E(f"MatAdd({A}, {B})")], {"deep": False}),
    ("MatMul.args_cnc", [E(f"MatMul(2, {A}, {B})")], {}),
    ("MatMul.args_cnc", [E(f"MatMul(2, {A}, {B})")], {"cset": True}),
    ("MatMul.args_cnc", [E(f"MatMul(2, 2, {A})")], {"cset": True}),
    ("MatMul.args_cnc", [E(f"MatMul(2, 2, {A})")], {"cset": True, "warn": False}),
    (
        "only_squares",
        [E(A), E("MatrixSymbol('X', 2, 3)"), E("MatrixSymbol('Y', 3, 2)")],
        {},
    ),
    ("bounds", [[1, 2, 3]], {}),
    ("bounds", [[E("n"), 2, E("m")]], {}),
    ("bounds", [[]], {}),
    ("blockcut", [E("MatrixSymbol('X', 4, 4)"), [2, 2], [1, 3]], {}),
]
for operation in ("lu", "qr", "eig", "svd"):
    CASES.append((operation, [E(A)], {}))
