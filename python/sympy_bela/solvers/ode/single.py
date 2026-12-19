"""``sympy.solvers.ode.single``: ``SingleODEProblem`` and the single-ODE
solver classes. The matching and the solutions are in Rust
(``bela_solvers::ode::single``); a class here names its solver."""

from __future__ import annotations

from functools import cached_property  # noqa: F401
from typing import ClassVar

import sympy_bela._sympy_bela as _r
from sympy_bela.core.expr import Expr  # noqa: F401
from sympy_bela.core.function import AppliedUndef  # noqa: F401
from sympy_bela.core.symbol import Symbol  # noqa: F401

__all__ = [
    "AlmostLinear",
    "Bernoulli",
    "Factorable",
    "FirstExact",
    "FirstLinear",
    "HomogeneousCoeffBest",
    "HomogeneousCoeffSubsDepDivIndep",
    "HomogeneousCoeffSubsIndepDivDep",
    "LieGroup",
    "LinearCoefficients",
    "Liouville",
    "NthAlgebraic",
    "NthLinearConstantCoeffHomogeneous",
    "NthLinearConstantCoeffUndeterminedCoefficients",
    "NthLinearConstantCoeffVariationOfParameters",
    "NthLinearEulerEqHomogeneous",
    "NthLinearEulerEqNonhomogeneousUndeterminedCoefficients",
    "NthLinearEulerEqNonhomogeneousVariationOfParameters",
    "NthOrderReducible",
    "ODEMatchError",
    "RationalRiccati",
    "RiccatiSpecial",
    "SecondHypergeometric",
    "SecondLinearAiry",
    "SecondLinearBessel",
    "SecondLinearBesselTransform",
    "SecondNonlinearAutonomousConserved",
    "Separable",
    "SeparableReduced",
    "SingleODEProblem",
    "SingleODESolver",
    "SinglePatternODESolver",
    "solver_map",
]


class ODEMatchError(NotImplementedError):
    """Raised if a SingleODESolver is asked to solve an ODE it does not
    match"""


class SingleODEProblem:
    """An ODE in one function of one variable, with the forms the solvers
    match on."""

    @property
    def order(self) -> int:
        return self._get_order()

    @property
    def eq_preprocessed(self):
        return self._get_cached_eq_preprocessed()

    @property
    def eq_high_order_free(self):
        return self._get_eq_high_order_free()

    @property
    def eq_expanded(self):
        return self._get_eq_expanded()

    @property
    def is_autonomous(self):
        return self._get_is_autonomous()


class SingleODESolver:
    """Base class of the single-ODE solvers."""

    hint: ClassVar[str]
    has_integral: ClassVar[bool]
    ode_problem: SingleODEProblem
    _matched: bool | None = None
    order: list | None = None
    #: The native solver (a SymPy class name), inherited by subclasses.
    _native: ClassVar[str | None] = None


_r._native_install(SingleODESolver, "SingleODESolver")


class SinglePatternODESolver(SingleODESolver):
    """Superclass of the solvers that match the ODE against a pattern."""


def _solver(name, base, hint, has_integral, order=None):
    cls = type(
        name,
        (base,),
        {
            "hint": hint,
            "has_integral": has_integral,
            "order": order,
            "_native": name,
            "__module__": __name__,
            "__qualname__": name,
        },
    )
    return cls


NthAlgebraic = _solver("NthAlgebraic", SingleODESolver, "nth_algebraic", True)
FirstExact = _solver("FirstExact", SinglePatternODESolver, "1st_exact", True, [1])
FirstLinear = _solver("FirstLinear", SinglePatternODESolver, "1st_linear", True, [1])
AlmostLinear = _solver(
    "AlmostLinear", SinglePatternODESolver, "almost_linear", True, [1]
)
Bernoulli = _solver("Bernoulli", SinglePatternODESolver, "Bernoulli", True, [1])
Factorable = _solver("Factorable", SingleODESolver, "factorable", False)
RiccatiSpecial = _solver(
    "RiccatiSpecial", SinglePatternODESolver, "Riccati_special_minus2", False, [1]
)
RationalRiccati = _solver(
    "RationalRiccati", SinglePatternODESolver, "1st_rational_riccati", False, [1]
)
SecondNonlinearAutonomousConserved = _solver(
    "SecondNonlinearAutonomousConserved",
    SinglePatternODESolver,
    "2nd_nonlinear_autonomous_conserved",
    True,
    [2],
)
Liouville = _solver("Liouville", SinglePatternODESolver, "Liouville", True, [2])
Separable = _solver("Separable", SinglePatternODESolver, "separable", True, [1])
SeparableReduced = _solver(
    "SeparableReduced", Separable, "separable_reduced", True, [1]
)
HomogeneousCoeffSubsDepDivIndep = _solver(
    "HomogeneousCoeffSubsDepDivIndep",
    SinglePatternODESolver,
    "1st_homogeneous_coeff_subs_dep_div_indep",
    True,
    [1],
)
HomogeneousCoeffSubsIndepDivDep = _solver(
    "HomogeneousCoeffSubsIndepDivDep",
    SinglePatternODESolver,
    "1st_homogeneous_coeff_subs_indep_div_dep",
    True,
    [1],
)


class HomogeneousCoeffBest(
    HomogeneousCoeffSubsIndepDivDep, HomogeneousCoeffSubsDepDivIndep
):
    hint = "1st_homogeneous_coeff_best"
    has_integral = False
    order: ClassVar[list | None] = [1]
    _native = "HomogeneousCoeffBest"


class LinearCoefficients(HomogeneousCoeffBest):
    hint = "linear_coefficients"
    has_integral = True
    order: ClassVar[list | None] = [1]
    _native = "LinearCoefficients"

    def _linear_coeff_match(self, expr, func):
        return _r._ode_linear_coeff_match(expr, func)


NthOrderReducible = _solver(
    "NthOrderReducible", SingleODESolver, "nth_order_reducible", False
)
SecondHypergeometric = _solver(
    "SecondHypergeometric", SingleODESolver, "2nd_hypergeometric", True
)
NthLinearConstantCoeffHomogeneous = _solver(
    "NthLinearConstantCoeffHomogeneous",
    SingleODESolver,
    "nth_linear_constant_coeff_homogeneous",
    False,
)
NthLinearConstantCoeffVariationOfParameters = _solver(
    "NthLinearConstantCoeffVariationOfParameters",
    SingleODESolver,
    "nth_linear_constant_coeff_variation_of_parameters",
    True,
)
NthLinearConstantCoeffUndeterminedCoefficients = _solver(
    "NthLinearConstantCoeffUndeterminedCoefficients",
    SingleODESolver,
    "nth_linear_constant_coeff_undetermined_coefficients",
    False,
)
NthLinearEulerEqHomogeneous = _solver(
    "NthLinearEulerEqHomogeneous",
    SingleODESolver,
    "nth_linear_euler_eq_homogeneous",
    False,
)
NthLinearEulerEqNonhomogeneousVariationOfParameters = _solver(
    "NthLinearEulerEqNonhomogeneousVariationOfParameters",
    SingleODESolver,
    "nth_linear_euler_eq_nonhomogeneous_variation_of_parameters",
    True,
)
NthLinearEulerEqNonhomogeneousUndeterminedCoefficients = _solver(
    "NthLinearEulerEqNonhomogeneousUndeterminedCoefficients",
    SingleODESolver,
    "nth_linear_euler_eq_nonhomogeneous_undetermined_coefficients",
    False,
)
SecondLinearBessel = _solver(
    "SecondLinearBessel", SingleODESolver, "2nd_linear_bessel", False
)
SecondLinearBesselTransform = _solver(
    "SecondLinearBesselTransform",
    SingleODESolver,
    "2nd_linear_bessel_transform",
    False,
    [2],
)
SecondLinearBesselTransform.__doc__ = (
    "Solve y'' + A*x**k*y = 0 by the native Bessel transformation. "
    "The generic family uses sqrt(A), with A != 0 and k != -2."
)
SecondLinearAiry = _solver(
    "SecondLinearAiry", SingleODESolver, "2nd_linear_airy", False
)
LieGroup = _solver("LieGroup", SingleODESolver, "lie_group", False)

solver_map = {
    "factorable": Factorable,
    "nth_linear_constant_coeff_homogeneous": NthLinearConstantCoeffHomogeneous,
    "nth_linear_euler_eq_homogeneous": NthLinearEulerEqHomogeneous,
    "nth_linear_constant_coeff_undetermined_coefficients": NthLinearConstantCoeffUndeterminedCoefficients,
    "nth_linear_euler_eq_nonhomogeneous_undetermined_coefficients": NthLinearEulerEqNonhomogeneousUndeterminedCoefficients,
    "separable": Separable,
    "1st_exact": FirstExact,
    "1st_linear": FirstLinear,
    "Bernoulli": Bernoulli,
    "Riccati_special_minus2": RiccatiSpecial,
    "1st_rational_riccati": RationalRiccati,
    "1st_homogeneous_coeff_best": HomogeneousCoeffBest,
    "1st_homogeneous_coeff_subs_indep_div_dep": HomogeneousCoeffSubsIndepDivDep,
    "1st_homogeneous_coeff_subs_dep_div_indep": HomogeneousCoeffSubsDepDivIndep,
    "almost_linear": AlmostLinear,
    "linear_coefficients": LinearCoefficients,
    "separable_reduced": SeparableReduced,
    "nth_linear_constant_coeff_variation_of_parameters": NthLinearConstantCoeffVariationOfParameters,
    "nth_linear_euler_eq_nonhomogeneous_variation_of_parameters": NthLinearEulerEqNonhomogeneousVariationOfParameters,
    "Liouville": Liouville,
    "2nd_linear_airy": SecondLinearAiry,
    "2nd_linear_bessel": SecondLinearBessel,
    "2nd_linear_bessel_transform": SecondLinearBesselTransform,
    "2nd_hypergeometric": SecondHypergeometric,
    "nth_order_reducible": NthOrderReducible,
    "2nd_nonlinear_autonomous_conserved": SecondNonlinearAutonomousConserved,
    "nth_algebraic": NthAlgebraic,
    "lie_group": LieGroup,
}

_by_class = {cls.__name__: cls for cls in solver_map.values()}


def _solver_class(name):
    return _by_class[name]


# Shared-table operations (scaffolded by just/native/new_op.py).

_r._native_install(SingleODEProblem, "SingleODEProblem")

_r._native_install(SinglePatternODESolver, "SinglePatternODESolver")
for _solver_type in solver_map.values():
    _r._native_install(_solver_type, _solver_type.__name__)
del _solver_type
