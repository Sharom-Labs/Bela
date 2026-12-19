"""``sympy.solvers``'s module layout: ``sympy_bela.solvers.inequalities`` holds
the inequality solvers, ``sympy_bela.solvers.solveset`` ``solveset`` and the
system solvers."""

from sympy_bela.solvers.deutils import ode_order
from sympy_bela.solvers.inequalities import (
    reduce_abs_inequalities,
    reduce_abs_inequality,
    reduce_inequalities,
    solve_poly_inequality,
    solve_rational_inequalities,
    solve_univariate_inequality,
)
from sympy_bela.solvers.ode import checkodesol, classify_ode, dsolve, homogeneous_order
from sympy_bela.solvers.pde import (
    checkpdesol,
    classify_pde,
    pde_separate,
    pde_separate_add,
    pde_separate_mul,
    pdsolve,
)
from sympy_bela.solvers.solvers import (
    checksol,
    solve,
    solve_linear,
    solve_linear_system,
    solve_linear_system_LU,
    solve_undetermined_coeffs,
)
from sympy_bela.solvers.solveset import (
    linear_eq_to_matrix,
    linsolve,
    nonlinsolve,
    solveset,
    substitution,
)

__all__ = [
    "checkodesol",
    "checkpdesol",
    "checksol",
    "classify_ode",
    "classify_pde",
    "dsolve",
    "homogeneous_order",
    "linear_eq_to_matrix",
    "linsolve",
    "nonlinsolve",
    "ode_order",
    "pde_separate",
    "pde_separate_add",
    "pde_separate_mul",
    "pdsolve",
    "reduce_abs_inequalities",
    "reduce_abs_inequality",
    "reduce_inequalities",
    "solve",
    "solve_linear",
    "solve_linear_system",
    "solve_linear_system_LU",
    "solve_poly_inequality",
    "solve_rational_inequalities",
    "solve_undetermined_coeffs",
    "solve_univariate_inequality",
    "solveset",
    "substitution",
]

from sympy_bela.solvers.recurr import rsolve, rsolve_hyper, rsolve_poly, rsolve_ratio

__all__ += ["rsolve", "rsolve_hyper", "rsolve_poly", "rsolve_ratio"]

from sympy_bela.core.singleton import S
from sympy_bela.solvers.solvers import nsolve

Complexes = S.Complexes

__all__ += ["Complexes", "nsolve"]

from sympy_bela.solvers.decompogen import decompogen
from sympy_bela.solvers.polysys import factor_system, solve_poly_system, solve_triangulated

__all__ += ["decompogen", "factor_system", "solve_poly_system", "solve_triangulated"]

from sympy_bela.solvers.solvers import det_quick, inv_quick

__all__ += ["det_quick", "inv_quick"]

from sympy_bela.solvers.simplex import linprog, lpmax, lpmin

__all__ += ["linprog", "lpmax", "lpmin"]

from sympy_bela.solvers.diophantine import diophantine

__all__ += ["diophantine"]

from sympy_bela.core.assumptions import check_assumptions, failing_assumptions

__all__ += ["check_assumptions", "failing_assumptions"]
