"""``MutableDenseMatrix`` (``Matrix``) and the module-level constructors
(``sympy.matrices.dense``).

The glue follows SymPy 1.14's ``sympy/matrices``, Copyright (c) SymPy
Development Team, BSD-3-Clause.
"""

from __future__ import annotations

import sys

import sympy_bela._sympy_bela as _r
from sympy_bela._sympy_bela import list2numpy, matrix2numpy, symarray
from sympy_bela.matrices.repmatrix import MutableRepMatrix, RepMatrix

__all__ = [
    "DenseMatrix",
    "GramSchmidt",
    "Matrix",
    "MutableDenseMatrix",
    "MutableMatrix",
    "casoratian",
    "diag",
    "eye",
    "hessian",
    "jordan_cell",
    "list2numpy",
    "matrix2numpy",
    "matrix_multiply_elementwise",
    "ones",
    "randMatrix",
    "rot_axis1",
    "rot_axis2",
    "rot_axis3",
    "rot_ccw_axis1",
    "rot_ccw_axis2",
    "rot_ccw_axis3",
    "rot_givens",
    "symarray",
    "wronskian",
    "zeros",
]


class DenseMatrix(RepMatrix):
    """An explicit matrix stored densely."""

    __slots__ = ()

    @property
    def _mat(self):
        from sympy_bela.utilities.exceptions import sympy_deprecation_warning

        sympy_deprecation_warning(
            """
            The private _mat attribute of Matrix is deprecated. Use the
            .flat() method instead.
            """,
            deprecated_since_version="1.9",
            active_deprecations_target="deprecated-private-matrix-attributes",
        )
        return self.flat()


_r._native_install(DenseMatrix, "DenseMatrix")


class MutableDenseMatrix(DenseMatrix, MutableRepMatrix):
    """``Matrix``: a mutable dense matrix."""

    # No __slots__: instances take attributes, as SymPy's do.
    _class_priority = 4


_r._native_install(MutableDenseMatrix, "MutableDenseMatrix")
MutableMatrix = Matrix = MutableDenseMatrix


randMatrix = _r._native_function("randMatrix", sys.modules[__name__])


# The shared native operations (`bela_native::ops::matrices::dense`).
eye = _r._native_function("eye", sys.modules[__name__])
zeros = _r._native_function("zeros", sys.modules[__name__])
ones = _r._native_function("ones", sys.modules[__name__])
diag = _r._native_function("diag", sys.modules[__name__])
hessian = _r._native_function("hessian", sys.modules[__name__])
wronskian = _r._native_function("wronskian", sys.modules[__name__])
casoratian = _r._native_function("casoratian", sys.modules[__name__])
rot_givens = _r._native_function("rot_givens", sys.modules[__name__])
rot_axis3 = _r._native_function("rot_axis3", sys.modules[__name__])
rot_axis2 = _r._native_function("rot_axis2", sys.modules[__name__])
rot_axis1 = _r._native_function("rot_axis1", sys.modules[__name__])
rot_ccw_axis3 = _r._native_function("rot_ccw_axis3", sys.modules[__name__])
rot_ccw_axis2 = _r._native_function("rot_ccw_axis2", sys.modules[__name__])
rot_ccw_axis1 = _r._native_function("rot_ccw_axis1", sys.modules[__name__])
jordan_cell = _r._native_function("jordan_cell", sys.modules[__name__])
matrix_multiply_elementwise = _r._native_function(
    "matrix_multiply_elementwise", sys.modules[__name__]
)
GramSchmidt = _r._native_function("GramSchmidt", sys.modules[__name__])
