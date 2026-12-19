"""Density operators for mixed states: a class shell over the Rust core
(``bela_physics::quantum::density``)."""

import sympy_bela._sympy_bela as _r
from sympy_bela import _physics_native as _qn
from sympy_bela.physics.quantum.matrixutils import (
    numpy_ndarray,
    scipy_sparse_matrix,
    to_numpy,
)
from sympy_bela.physics.quantum.operator import HermitianOperator
from sympy_bela.physics.quantum.qexpr import _method
from sympy_bela.physics.quantum.represent import represent  # noqa: F401 - live native-kernel global

# As SymPy's density module does; importing it registers the Tr class
# fidelity and the partial trace build.
from sympy_bela.physics.quantum.trace import Tr  # noqa: F401
from sympy_bela.sympy import Matrix, S  # noqa: F401 - live native-kernel globals

__all__ = ["Density", "entropy", "fidelity"]


class Density(HermitianOperator):
    """Density operator for representing mixed states."""

    _q_role = "Density"

    _represent = _method("_represent")
    _eval_trace = _method("_eval_trace")


def entropy(density):
    """Compute the entropy of a matrix/density object."""
    if isinstance(density, scipy_sparse_matrix):
        density = to_numpy(density)
    if isinstance(density, numpy_ndarray):
        import numpy as np

        eigvals = np.linalg.eigvals(density)
        return -np.sum(eigvals * np.log(eigvals))
    from sympy_bela.matrices import MutableDenseMatrix

    if not isinstance(density, (Density, MutableDenseMatrix)):
        raise ValueError("numpy.ndarray, scipy.sparse or SymPy matrix expected")  # noqa: TRY004
    return _qn.q_call("entropy", density)


_r._native_install(Density, "Density")


# Shared-table operations (scaffolded by just/native/new_op.py).
import sys as _sys

fidelity = _r._native_function("fidelity", _sys.modules[__name__])
