"""SymPy's ``sympy.codegen.matrix_nodes``: matrix operations as AST nodes
(``MatrixSolve``, a matrix expression whose shape and derivative are
Rust's)."""

import sympy_bela._sympy_bela.codegen as _cg
from sympy_bela.codegen.ast import Token
from sympy_bela.core.sympify import sympify  # noqa: F401
from sympy_bela.matrices import MatrixExpr


class MatrixSolve(Token, MatrixExpr):
    """Represents an operation to solve a linear matrix equation."""

    __slots__ = ()
    __new__ = _cg.codegen_new


_cg.register_classes("matrix_nodes", {"MatrixSolve": MatrixSolve})
