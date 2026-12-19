"""SymPy's ``sympy.functions.special``: the special functions, one module
per SymPy module (``delta_functions``, ``gamma_functions``,
``zeta_functions``, ``beta_functions``, ``polynomials``,
``error_functions``, ``hyper``, ``tensor_functions``,
``mathieu_functions``, ``singularity_functions``)."""

from sympy_bela.functions.special import (
    bessel,
    beta_functions,
    bsplines,
    delta_functions,
    elliptic_integrals,
    error_functions,
    gamma_functions,
    mathieu_functions,
    polynomials,
    singularity_functions,
    spherical_harmonics,
    tensor_functions,
    zeta_functions,
)

# SymPy's package binds only its modules (each name is in its module).
__all__ = [
    "bessel",
    "beta_functions",
    "bsplines",
    "delta_functions",
    "elliptic_integrals",
    "error_functions",
    "gamma_functions",
    "mathieu_functions",
    "polynomials",
    "singularity_functions",
    "spherical_harmonics",
    "tensor_functions",
    "zeta_functions",
]
