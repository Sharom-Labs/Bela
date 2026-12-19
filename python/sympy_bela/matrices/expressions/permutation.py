"""``PermutationMatrix`` and ``MatrixPermute``
(``sympy.matrices.expressions.permutation``); their shapes, entries,
powers, inverses, determinants and rewrites are in Rust
(``bela_matrices::expressions::permutation``)."""

from __future__ import annotations

import sympy_bela._sympy_bela as _r
from sympy_bela.core import S
from sympy_bela.core.sympify import _sympify
from sympy_bela.matrices.expressions.matexpr import MatrixExpr

__all__ = ["MatrixPermute", "PermutationMatrix"]


class PermutationMatrix(MatrixExpr):
    """The permutation matrix of a ``Permutation``: the ``i``-th row is
    the ``perm(i)``-th row of the identity."""

    __slots__ = ()

    def __new__(cls, perm):
        return _r._mat_new("PermutationMatrix", [_sympify(perm)])

    @property
    def shape(self):
        size = self.args[0].size
        return (size, size)

    def _eval_rewrite_as_BlockDiagMatrix(self, *args, **kwargs):
        return _r._mat_method("permutation_rewrite_block_diag", self)


class MatrixPermute(MatrixExpr):
    """The rows (``axis=0``) or columns (``axis=1``) of a matrix
    permuted."""

    __slots__ = ()

    def __new__(cls, mat, perm, axis=S.Zero):
        return _r._mat_new(
            "MatrixPermute", [_sympify(mat), _sympify(perm), _sympify(axis)]
        )

    def _eval_rewrite_as_MatMul(self, *args, **kwargs):
        from sympy_bela.matrices.expressions.matmul import MatMul

        mat, perm, axis = self.args
        if kwargs.get("deep", True):
            mat = mat.rewrite(MatMul)
        return _r._mat_method("permute_rewrite_matmul", self.func(mat, perm, axis))


_r._register_more(
    {"PermutationMatrix": PermutationMatrix, "MatrixPermute": MatrixPermute}
)
_r._native_install(PermutationMatrix, "PermutationMatrix")
_r._native_install(MatrixPermute, "MatrixPermute")
