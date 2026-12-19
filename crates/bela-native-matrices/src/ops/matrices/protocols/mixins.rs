//! SymPy's deprecated matrix mixins (`sympy.matrices.common`'s
//! `MatrixShaping` ... and `sympy.matrices.matrices`' `MatrixDeterminant`
//! ...) define methods that `MatrixBase` has too: each is the same
//! operation, installed on the mixin under SymPy's name there.

use crate::op::Op;

macro_rules! mixin {
    ($($stat:ident = $base:path, $module:literal, $class:literal, $name:literal;)*) => {
        $(
            pub static $stat: Op = Op::alias(
                &$base,
                concat!($class, ".", $name),
                concat!("sympy.matrices.", $module, ".", $class, ".", $name),
                $class,
            );
        )*
    };
}

mixin! {
    SHAPING_COL_JOIN = super::COL_JOIN, "common", "MatrixShaping", "col_join";
    SHAPING_ROW_JOIN = super::ROW_JOIN, "common", "MatrixShaping", "row_join";
    SHAPING_DIAGONAL = super::DIAGONAL, "common", "MatrixShaping", "diagonal";
    SHAPING_GET_DIAG_BLOCKS = super::GET_DIAG_BLOCKS, "common", "MatrixShaping", "get_diag_blocks";
    SHAPING_RESHAPE = super::RESHAPE, "common", "MatrixShaping", "reshape";
    SHAPING_VEC = super::VEC, "common", "MatrixShaping", "vec";
    SHAPING_VECH = super::VECH, "common", "MatrixShaping", "vech";
    SHAPING_ROW_INSERT = super::ROW_INSERT, "common", "MatrixShaping", "row_insert";
    SHAPING_COL_INSERT = super::COL_INSERT, "common", "MatrixShaping", "col_insert";
    PROPERTIES_IS_DIAGONAL = super::IS_DIAGONAL, "common", "MatrixProperties", "is_diagonal";
    OPERATIONS_ADJOINT = super::ADJOINT, "common", "MatrixOperations", "adjoint";
    OPERATIONS_CONJUGATE = super::CONJUGATE, "common", "MatrixOperations", "conjugate";
    OPERATIONS_LOWER_TRIANGULAR = super::LOWER_TRIANGULAR, "common", "MatrixOperations", "lower_triangular";
    OPERATIONS_UPPER_TRIANGULAR = super::UPPER_TRIANGULAR, "common", "MatrixOperations", "upper_triangular";
    OPERATIONS_ROT90 = super::ROT90, "common", "MatrixOperations", "rot90";
    OPERATIONS_TRACE = super::TRACE, "common", "MatrixOperations", "trace";
    OPERATIONS_TRANSPOSE = super::TRANSPOSE, "common", "MatrixOperations", "transpose";
    DETERMINANT_ADJUGATE = super::ADJUGATE, "matrices", "MatrixDeterminant", "adjugate";
    DETERMINANT_CHARPOLY = super::CHARPOLY, "matrices", "MatrixDeterminant", "charpoly";
    DETERMINANT_COFACTOR = super::COFACTOR, "matrices", "MatrixDeterminant", "cofactor";
    DETERMINANT_COFACTOR_MATRIX = super::COFACTOR_MATRIX, "matrices", "MatrixDeterminant", "cofactor_matrix";
    DETERMINANT_DET = super::DET, "matrices", "MatrixDeterminant", "det";
    DETERMINANT_MINOR = super::MINOR, "matrices", "MatrixDeterminant", "minor";
    DETERMINANT_MINOR_SUBMATRIX = super::MINOR_SUBMATRIX, "matrices", "MatrixDeterminant", "minor_submatrix";
    DETERMINANT_PER = super::PER, "matrices", "MatrixDeterminant", "per";
    REDUCTIONS_ECHELON_FORM = super::ECHELON_FORM, "matrices", "MatrixReductions", "echelon_form";
    REDUCTIONS_RANK = super::RANK, "matrices", "MatrixReductions", "rank";
    REDUCTIONS_RREF = super::RREF, "matrices", "MatrixReductions", "rref";
    SUBSPACES_COLUMNSPACE = super::COLUMNSPACE, "matrices", "MatrixSubspaces", "columnspace";
    SUBSPACES_NULLSPACE = super::NULLSPACE, "matrices", "MatrixSubspaces", "nullspace";
    SUBSPACES_ROWSPACE = super::ROWSPACE, "matrices", "MatrixSubspaces", "rowspace";
    EIGEN_BIDIAGONAL_DECOMPOSITION = super::BIDIAGONAL_DECOMPOSITION, "matrices", "MatrixEigen", "bidiagonal_decomposition";
    EIGEN_BIDIAGONALIZE = super::BIDIAGONALIZE, "matrices", "MatrixEigen", "bidiagonalize";
    EIGEN_SINGULAR_VALUES = super::SINGULAR_VALUES, "matrices", "MatrixEigen", "singular_values";
    DEPRECATED_BERKOWITZ_DET = super::BERKOWITZ_DET, "matrices", "MatrixDeprecated", "berkowitz_det";
    DEPRECATED_COFACTOR_MATRIX = super::COFACTOR_MATRIX_ALIAS, "matrices", "MatrixDeprecated", "cofactorMatrix";
    DEPRECATED_DET_LU_DECOMPOSITION = super::DET_LU_DECOMPOSITION, "matrices", "MatrixDeprecated", "det_LU_decomposition";
    DEPRECATED_DET_BAREIS = super::DET_BAREIS, "matrices", "MatrixDeprecated", "det_bareis";
    DEPRECATED_MINOR_ENTRY = super::MINOR_ENTRY, "matrices", "MatrixDeprecated", "minorEntry";
    DEPRECATED_MINOR_MATRIX = super::MINOR_MATRIX, "matrices", "MatrixDeprecated", "minorMatrix";
    EIGEN_EIGENVALS = super::EIGENVALS, "matrices", "MatrixEigen", "eigenvals";
    EIGEN_EIGENVECTS = super::EIGENVECTS, "matrices", "MatrixEigen", "eigenvects";
    EIGEN_IS_DIAGONALIZABLE = super::IS_DIAGONALIZABLE, "matrices", "MatrixEigen", "is_diagonalizable";
    EIGEN_DIAGONALIZE = super::DIAGONALIZE, "matrices", "MatrixEigen", "diagonalize";
    EIGEN_JORDAN_FORM = super::JORDAN_FORM, "matrices", "MatrixEigen", "jordan_form";
    EIGEN_LEFT_EIGENVECTS = super::LEFT_EIGENVECTS, "matrices", "MatrixEigen", "left_eigenvects";
    SPECIAL_DIAG = super::DIAG, "common", "MatrixSpecial", "diag";
    SPECIAL_EYE = super::EYE, "common", "MatrixSpecial", "eye";
    SPECIAL_JORDAN_BLOCK = super::JORDAN_BLOCK, "common", "MatrixSpecial", "jordan_block";
    SPECIAL_ONES = super::ONES, "common", "MatrixSpecial", "ones";
    SPECIAL_ZEROS = super::ZEROS, "common", "MatrixSpecial", "zeros";
    SPECIAL_COMPANION = super::COMPANION, "common", "MatrixSpecial", "companion";
    SPECIAL_WILKINSON = super::WILKINSON, "common", "MatrixSpecial", "wilkinson";
    PROPERTIES_IS_SYMBOLIC = super::IS_SYMBOLIC, "common", "MatrixProperties", "is_symbolic";
    PROPERTIES_IS_SYMMETRIC = super::IS_SYMMETRIC, "common", "MatrixProperties", "is_symmetric";
    OPERATIONS_PERMUTE = super::PERMUTE, "common", "MatrixOperations", "permute";
    OPERATIONS_PERMUTE_COLS = super::PERMUTE_COLS, "common", "MatrixOperations", "permute_cols";
    OPERATIONS_PERMUTE_ROWS = super::PERMUTE_ROWS, "common", "MatrixOperations", "permute_rows";
    SUBSPACES_ORTHOGONALIZE = super::ORTHOGONALIZE, "matrices", "MatrixSubspaces", "orthogonalize";
    REDUCTIONS_RREF_RHS = super::RREF_RHS, "matrices", "MatrixReductions", "rref_rhs";
    IMMUTABLE_IS_DIAGONALIZABLE = super::IS_DIAGONALIZABLE, "immutable", "ImmutableRepMatrix", "is_diagonalizable";
    OPERATIONS_SUBS = super::SUBS, "common", "MatrixOperations", "subs";
    ARITHMETIC_MULTIPLY_ELEMENTWISE = super::MULTIPLY_ELEMENTWISE, "common", "MatrixArithmetic", "multiply_elementwise";
    SHAPING_HSTACK = super::HSTACK, "common", "MatrixShaping", "hstack";
    SHAPING_VSTACK = super::VSTACK, "common", "MatrixShaping", "vstack";
    SHAPING_TOLIST = super::TOLIST, "common", "MatrixShaping", "tolist";
    SHAPING_TODOK = super::TODOK, "common", "MatrixShaping", "todok";
    PROPERTIES_VALUES = super::VALUES, "common", "MatrixProperties", "values";
    PROPERTIES_HAS = super::HAS, "common", "MatrixProperties", "has";
    PROPERTIES_ATOMS = super::ATOMS, "common", "MatrixProperties", "atoms";
    OPERATIONS_XREPLACE = super::XREPLACE, "common", "MatrixOperations", "xreplace";
    OPERATIONS_DOIT = super::DOIT, "common", "MatrixOperations", "doit";
    OPERATIONS_EVALF = super::EVALF, "common", "MatrixOperations", "evalf";
    OPERATIONS_N = super::N, "common", "MatrixOperations", "n";
    OPERATIONS_EXPAND = super::EXPAND, "common", "MatrixOperations", "expand";
    OPERATIONS_SIMPLIFY = super::SIMPLIFY, "common", "MatrixOperations", "simplify";
    CALCULUS_DIFF = super::DIFF, "matrices", "MatrixCalculus", "diff";
    CALCULUS_INTEGRATE = super::INTEGRATE, "matrices", "MatrixCalculus", "integrate";
    CALCULUS_LIMIT = super::LIMIT, "matrices", "MatrixCalculus", "limit";
    CALCULUS_JACOBIAN = super::JACOBIAN, "matrices", "MatrixCalculus", "jacobian";
}
