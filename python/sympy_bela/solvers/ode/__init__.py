"""SymPy's ``sympy.solvers.ode`` package (the solvers are in Rust,
``bela_solvers::ode``)."""

# The submodules SymPy's package loads (single.py imports them).
from sympy_bela.solvers.ode import (  # noqa: F401
    hypergeometric,
    lie_group,
    nonhomogeneous,
    riccati,
    single,
    subscheck,
    systems,
)
from sympy_bela.solvers.ode.ode import (
    allhints,
    checkinfsol,
    classify_ode,
    constantsimp,
    dsolve,
    homogeneous_order,
    infinitesimals,
)
from sympy_bela.solvers.ode.subscheck import checkodesol
from sympy_bela.solvers.ode.systems import canonical_odes, linear_ode_to_matrix, linodesolve

__all__ = [
    "allhints",
    "canonical_odes",
    "checkinfsol",
    "checkodesol",
    "classify_ode",
    "constantsimp",
    "dsolve",
    "homogeneous_order",
    "infinitesimals",
    "linear_ode_to_matrix",
    "linodesolve",
]
