"""Private matrix helper aliases backed by the shared native operation table."""

from sympy_bela import _sympy_bela as _r

# Keep the private extension names used by the SymPy-shaped shells. No Python
# argument parser or second mathematical implementation lives here.
for _name, _operation in (
    ("_mat_creation_inputs", "_slim_ma1_creation_inputs"),
    ("_mat_new", "_slim_ma1_new"),
    ("_mat_method", "_slim_ma1_method"),
    ("_mat_doit", "_slim_ma1_doit"),
    ("_mat_binop", "_slim_ma1_binary"),
    ("_mat_slice", "_slim_ma1_slice"),
    ("_block_rule", "_slim_ma1_block_rule"),
    ("_mat_unary", "_slim_ma1_unary"),
    ("_mat_pow_by", "_slim_ma1_power"),
    ("_mat_struct1", "_slim_ma1_struct1"),
    ("_mat_struct2", "_slim_ma1_struct2"),
    ("_mat_structure", "_slim_ma1_structure"),
    ("_mat_element_kind", "_slim_ma1_element_kind"),
    ("_mat_definite", "_slim_ma1_definite"),
    ("_mat_qr", "_slim_ma1_qr"),
    ("_mat_add", "_slim_ma1_add"),
    ("_mat_sub", "_slim_ma1_sub"),
    ("_mat_mul", "_slim_ma1_mul"),
    ("_mat_scalar_mul", "_slim_ma1_scalar_mul"),
    ("_mat_pow", "_slim_ma1_pow"),
    ("_mat_eigenvects_dom", "_slim_ma1_eigenvects_dom"),
    ("_dotprodsimp", "_slim_ma1_dotprodsimp"),
    ("_mat_expand_zero", "_slim_ma1_expand_zero"),
    ("_get_dotprodsimp", "_slim_ma1_get_dotprodsimp"),
    ("_set_dotprodsimp", "_slim_ma1_set_dotprodsimp"),
    ("_mat_det_method", "_slim_ma1_det_method"),
    ("_mat_verify_invertible", "_slim_ma1_verify_invertible"),
    ("_find_reasonable_pivot", "_slim_ma1_find_pivot"),
    ("_find_reasonable_pivot_naive", "_slim_ma1_find_pivot_naive"),
):
    setattr(_r, _name, _r._native_function(_operation))

del _name, _operation, _r
