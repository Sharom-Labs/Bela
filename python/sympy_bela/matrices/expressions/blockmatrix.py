"""``BlockMatrix`` and ``BlockDiagMatrix``
(``sympy.matrices.expressions.blockmatrix``)."""

from __future__ import annotations

import sys

import sympy_bela._sympy_bela as _r
from sympy_bela.core.sympify import _sympify
from sympy_bela.matrices.expressions.matexpr import MatrixExpr
from sympy_bela.matrices.utilities import _is_sequence

__all__ = ["BlockDiagMatrix", "BlockMatrix", "block_collapse"]


def _global():
    from sympy_bela.assumptions import global_assumptions

    return [_sympify(a) for a in global_assumptions]


def _rule(name, expr, other=None, **kw):
    return _r._block_rule(name, _sympify(expr), _global(), other, **kw)


_NOT_BLOCKS = "expecting a sequence of 1 or more rows containing Matrices."


class BlockMatrix(MatrixExpr):
    """A matrix of matrices: ``BlockMatrix([[A, B], [C, D]])``."""

    __slots__ = ()

    def __new__(cls, *args, **kwargs):
        from sympy_bela.matrices.matrixbase import MatrixBase

        def is_mat(x):
            return getattr(x, "is_Matrix", False)

        if (
            len(args) != 1
            or not _is_sequence(args[0])
            or len({is_mat(r) for r in args[0]}) != 1
        ):
            raise ValueError(_NOT_BLOCKS)
        rows = args[0]
        if isinstance(rows, MatrixBase):
            rows = rows.tolist()
        elif rows and is_mat(rows[0]):
            rows = [rows]
        rows = [[_sympify(m) for m in r] for r in rows]
        return _r._block_new(rows)

    blocks = property(_r._native_function("_block_blocks", sys.modules[__name__]))

    @property
    def blockshape(self):
        return self.blocks.shape

    @property
    def rowblocksizes(self):
        return list(_r._block_sizes(self)[0])

    @property
    def colblocksizes(self):
        return list(_r._block_sizes(self)[1])

    @property
    def is_structurally_symmetric(self):
        return self.rowblocksizes == self.colblocksizes

    def _blockadd(self, other):
        return _rule("_blockadd", self, _sympify(other))

    def _blockmul(self, other):
        return _rule("_blockmul", self, _sympify(other))


class BlockDiagMatrix(BlockMatrix):
    """A block diagonal matrix: ``BlockDiagMatrix(A, B)``."""

    __slots__ = ()

    def __new__(cls, *mats):
        return _r._mat_new("BlockDiagMatrix", [_sympify(m) for m in mats])

    @property
    def diag(self):
        return self.args


block_collapse = _r._native_function("block_collapse", sys.modules[__name__])


_r._register_more({c.__name__: c for c in (BlockMatrix, BlockDiagMatrix)})

bc_matadd = _r._native_function("bc_matadd", sys.modules[__name__])
bc_block_plus_ident = _r._native_function("bc_block_plus_ident", sys.modules[__name__])
bc_dist = _r._native_function("bc_dist", sys.modules[__name__])
bc_matmul = _r._native_function("bc_matmul", sys.modules[__name__])
bc_transpose = _r._native_function("bc_transpose", sys.modules[__name__])
bc_inverse = _r._native_function("bc_inverse", sys.modules[__name__])
bc_unpack = _r._native_function("bc_unpack", sys.modules[__name__])
deblock = _r._native_function("deblock", sys.modules[__name__])
reblock_2x2 = _r._native_function("reblock_2x2", sys.modules[__name__])
blockcut = _r._native_function("blockcut", sys.modules[__name__])
bounds = _r._native_function("bounds", sys.modules[__name__])
blockinverse_1x1 = _r._native_function("blockinverse_1x1", sys.modules[__name__])
blockinverse_2x2 = _r._native_function("blockinverse_2x2", sys.modules[__name__])

_r._native_install(BlockMatrix, "BlockMatrix")

_r._native_install(BlockDiagMatrix, "BlockDiagMatrix")
