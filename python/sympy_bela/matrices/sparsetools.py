"""SymPy's ``sympy.matrices.sparsetools``: ``banded`` (a shared native operation) and the
conversions between a ``SparseMatrix`` and the CSR lists
``[A, JA, IA, shape]``.

The glue follows SymPy 1.14's ``sympy/matrices/sparsetools.py``,
Copyright (c) SymPy Development Team, BSD-3-Clause.
"""

from __future__ import annotations

import sys

from sympy_bela import _sympy_bela as _r
from sympy_bela.matrices.sparse import MutableSparseMatrix as SparseMatrix


def _doktocsr(dok):
    """Converts a sparse matrix to Compressed Sparse Row (CSR) format:
    ``[A, JA, IA, shape]``."""
    row, JA, A = [list(i) for i in zip(*dok.row_list())]
    IA = [0] * ((row[0] if row else 0) + 1)
    for i, r in enumerate(row):
        IA.extend([i] * (r - row[i - 1]))  # if i = 0 nothing is extended
    IA.extend([len(A)] * (dok.rows - len(IA) + 1))
    shape = [dok.rows, dok.cols]
    return [A, JA, IA, shape]


def _csrtodok(csr):
    """Converts a CSR representation to DOK representation."""
    smat = {}
    A, JA, IA, shape = csr
    for i in range(len(IA) - 1):
        indices = slice(IA[i], IA[i + 1])
        for l, m in zip(A[indices], JA[indices]):
            smat[i, m] = l
    return SparseMatrix(*shape, smat)


banded = _r._native_function("banded", sys.modules[__name__])
