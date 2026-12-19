"""Representing quantum expressions in a basis: a shell over the Rust core
(``bela_physics::quantum::represent``)."""

import sympy_bela._sympy_bela as _r
from sympy_bela import _physics_native as _qn

# The eigenstates of the operator bases (``operatorset``'s mapping).
from sympy_bela.physics.quantum import operatorset as _operatorset  # noqa: F401
from sympy_bela.physics.quantum._native import q_fn as _q_fn

__all__ = [  # noqa: RUF022 - SymPy's order
    "represent",
    "rep_innerproduct",
    "rep_expectation",
    "integrate_result",
    "get_basis",
    "enumerate_states",
]


def represent(expr, **options):
    """Represent the quantum expression in the given basis."""
    from sympy_bela.matrices import ImmutableDenseMatrix, Matrix

    format = options.get("format", "sympy")
    if format in ("numpy", "scipy.sparse"):
        # Computed exactly, then handed to numpy or scipy.sparse.
        from sympy_bela.physics.quantum import matrixutils

        r = represent(expr, **{**options, "format": "sympy"})
        if not isinstance(r, Matrix):
            return _sympy_to_scalar(r)
        dtype = _q_fn("represent_dtype", expr)
        if format == "numpy":
            return matrixutils.to_numpy(r, dtype=dtype)
        return matrixutils.to_scipy_sparse(r, dtype=dtype)
    r, immutable = _qn.q_represent(expr, **options)
    # A matrix is mutable unless an immutable one went into it.
    return Matrix(r) if isinstance(r, ImmutableDenseMatrix) and not immutable else r


def _sympy_to_scalar(e):
    """A numerical prefactor as a Python number (numpy/scipy.sparse
    formats)."""
    if e.is_Integer:
        return int(e)
    if e.is_Float or e.is_Rational:
        return float(e)
    if e.is_number:
        return complex(e)
    raise TypeError(f"Expected number, got: {e!r}")


import sys as _sys

rep_innerproduct = _r._native_function("rep_innerproduct", _sys.modules[__name__])
rep_expectation = _r._native_function("rep_expectation", _sys.modules[__name__])
integrate_result = _r._native_function("integrate_result", _sys.modules[__name__])
get_basis = _r._native_function("get_basis", _sys.modules[__name__])
enumerate_states = _r._native_function("enumerate_states", _sys.modules[__name__])
