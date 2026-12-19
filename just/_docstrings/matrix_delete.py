"""Private shaping hooks; keep additions to the shared matrix docs additive."""

from .matrices import PRIVATE_FUNCTIONS as _MATRIX_FUNCTIONS

PRIVATE_FUNCTIONS = {
    module: _MATRIX_FUNCTIONS.get(module, ()) + helpers
    for module, helpers in {
        "sympy.matrices.matrixbase": (
            "MatrixBase._eval_col_del",
            "MatrixBase._eval_row_del",
        ),
        "sympy.matrices.repmatrix": (
            "MutableRepMatrix._eval_col_del",
            "MutableRepMatrix._eval_row_del",
        ),
        "sympy.matrices.common": (
            "MatrixShaping._eval_col_del",
            "MatrixShaping._eval_row_del",
        ),
    }.items()
}
