"""Stored entry views, flat class methods and sparse dictionary conversion."""

from _native_case_types import SM, M

CASES = []
for name in [
    "MatrixBase.flat",
    "RepMatrix.flat",
    "MatrixBase.todod",
    "MatrixShaping.todod",
]:
    CASES += [(name, [M(x)], {}) for x in ["()", "((1,0),(0,x))", "((1,2,3),)"]]
for name in [
    "SparseRepMatrix.row_list",
    "SparseRepMatrix.col_list",
    "SparseRepMatrix.nnz",
]:
    CASES += [(name, [SM(x)], {}) for x in ["()", "((1,0),(x,2))", "((0,0,0),)"]]
