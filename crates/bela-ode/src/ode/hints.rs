//! The hint names: `allhints` (`sympy/solvers/ode/ode.py`) in order of
//! preference, and the single-ODE solvers of `solver_map`
//! (`sympy/solvers/ode/single.py`) in the order `classify_ode` tries them.
#[allow(unused_imports)]
use crate::prelude::*;

/// `allhints`: every hint `classify_ode` can return, most preferred first.
pub const ALLHINTS: &[&str] = &[
    "factorable",
    "nth_algebraic",
    "separable",
    "1st_exact",
    "1st_linear",
    "Bernoulli",
    "1st_rational_riccati",
    "Riccati_special_minus2",
    "1st_homogeneous_coeff_best",
    "1st_homogeneous_coeff_subs_indep_div_dep",
    "1st_homogeneous_coeff_subs_dep_div_indep",
    "almost_linear",
    "linear_coefficients",
    "separable_reduced",
    "1st_power_series",
    "lie_group",
    "nth_linear_constant_coeff_homogeneous",
    "nth_linear_euler_eq_homogeneous",
    "nth_linear_constant_coeff_undetermined_coefficients",
    "nth_linear_euler_eq_nonhomogeneous_undetermined_coefficients",
    "nth_linear_constant_coeff_variation_of_parameters",
    "nth_linear_euler_eq_nonhomogeneous_variation_of_parameters",
    "Liouville",
    "2nd_linear_airy",
    "2nd_linear_bessel",
    "2nd_linear_bessel_transform",
    "2nd_hypergeometric",
    "2nd_hypergeometric_Integral",
    "nth_order_reducible",
    "2nd_linear_kovacic",
    "2nd_nonlinear_reducible",
    "2nd_power_series_ordinary",
    "2nd_power_series_regular",
    "nth_algebraic_Integral",
    "separable_Integral",
    "1st_exact_Integral",
    "1st_linear_Integral",
    "Bernoulli_Integral",
    "1st_homogeneous_coeff_subs_indep_div_dep_Integral",
    "1st_homogeneous_coeff_subs_dep_div_indep_Integral",
    "almost_linear_Integral",
    "linear_coefficients_Integral",
    "separable_reduced_Integral",
    "nth_linear_constant_coeff_variation_of_parameters_Integral",
    "nth_linear_euler_eq_nonhomogeneous_variation_of_parameters_Integral",
    "Liouville_Integral",
    "2nd_nonlinear_autonomous_conserved",
    "2nd_nonlinear_autonomous_conserved_Integral",
];

/// A single-ODE solver of `solver_map`.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Hash)]
pub enum Hint {
    Factorable,
    NthLinearConstantCoeffHomogeneous,
    NthLinearEulerEqHomogeneous,
    NthLinearConstantCoeffUndeterminedCoefficients,
    NthLinearEulerEqNonhomogeneousUndeterminedCoefficients,
    Separable,
    FirstExact,
    FirstLinear,
    Bernoulli,
    RiccatiSpecial,
    RationalRiccati,
    HomogeneousCoeffBest,
    HomogeneousCoeffSubsIndepDivDep,
    HomogeneousCoeffSubsDepDivIndep,
    AlmostLinear,
    LinearCoefficients,
    SeparableReduced,
    NthLinearConstantCoeffVariationOfParameters,
    NthLinearEulerEqNonhomogeneousVariationOfParameters,
    Liouville,
    SecondLinearAiry,
    SecondLinearBessel,
    SecondLinearBesselTransform,
    SecondHypergeometric,
    NthOrderReducible,
    SecondNonlinearAutonomousConserved,
    NthAlgebraic,
    LieGroup,
    SecondLinearKovacic,
    SecondNonlinearReducible,
}

use Hint::*;

/// `solver_map`, in its order.
pub const SOLVER_MAP: &[Hint] = &[
    Factorable,
    NthLinearConstantCoeffHomogeneous,
    NthLinearEulerEqHomogeneous,
    NthLinearConstantCoeffUndeterminedCoefficients,
    NthLinearEulerEqNonhomogeneousUndeterminedCoefficients,
    Separable,
    FirstExact,
    FirstLinear,
    Bernoulli,
    RiccatiSpecial,
    RationalRiccati,
    HomogeneousCoeffBest,
    HomogeneousCoeffSubsIndepDivDep,
    HomogeneousCoeffSubsDepDivIndep,
    AlmostLinear,
    LinearCoefficients,
    SeparableReduced,
    NthLinearConstantCoeffVariationOfParameters,
    NthLinearEulerEqNonhomogeneousVariationOfParameters,
    Liouville,
    SecondLinearAiry,
    SecondLinearBessel,
    SecondLinearBesselTransform,
    SecondHypergeometric,
    NthOrderReducible,
    SecondNonlinearAutonomousConserved,
    NthAlgebraic,
    LieGroup,
    SecondLinearKovacic,
    SecondNonlinearReducible,
];

impl Hint {
    pub fn name(self) -> &'static str {
        match self {
            Factorable => "factorable",
            NthLinearConstantCoeffHomogeneous => "nth_linear_constant_coeff_homogeneous",
            NthLinearEulerEqHomogeneous => "nth_linear_euler_eq_homogeneous",
            NthLinearConstantCoeffUndeterminedCoefficients => {
                "nth_linear_constant_coeff_undetermined_coefficients"
            }
            NthLinearEulerEqNonhomogeneousUndeterminedCoefficients => {
                "nth_linear_euler_eq_nonhomogeneous_undetermined_coefficients"
            }
            Separable => "separable",
            FirstExact => "1st_exact",
            FirstLinear => "1st_linear",
            Bernoulli => "Bernoulli",
            RiccatiSpecial => "Riccati_special_minus2",
            RationalRiccati => "1st_rational_riccati",
            HomogeneousCoeffBest => "1st_homogeneous_coeff_best",
            HomogeneousCoeffSubsIndepDivDep => "1st_homogeneous_coeff_subs_indep_div_dep",
            HomogeneousCoeffSubsDepDivIndep => "1st_homogeneous_coeff_subs_dep_div_indep",
            AlmostLinear => "almost_linear",
            LinearCoefficients => "linear_coefficients",
            SeparableReduced => "separable_reduced",
            NthLinearConstantCoeffVariationOfParameters => {
                "nth_linear_constant_coeff_variation_of_parameters"
            }
            NthLinearEulerEqNonhomogeneousVariationOfParameters => {
                "nth_linear_euler_eq_nonhomogeneous_variation_of_parameters"
            }
            Liouville => "Liouville",
            SecondLinearAiry => "2nd_linear_airy",
            SecondLinearBessel => "2nd_linear_bessel",
            SecondLinearBesselTransform => "2nd_linear_bessel_transform",
            SecondHypergeometric => "2nd_hypergeometric",
            NthOrderReducible => "nth_order_reducible",
            SecondNonlinearAutonomousConserved => "2nd_nonlinear_autonomous_conserved",
            NthAlgebraic => "nth_algebraic",
            LieGroup => "lie_group",
            SecondLinearKovacic => "2nd_linear_kovacic",
            SecondNonlinearReducible => "2nd_nonlinear_reducible",
        }
    }

    /// The SymPy class name of the solver.
    pub fn class_name(self) -> &'static str {
        match self {
            Factorable => "Factorable",
            NthLinearConstantCoeffHomogeneous => "NthLinearConstantCoeffHomogeneous",
            NthLinearEulerEqHomogeneous => "NthLinearEulerEqHomogeneous",
            NthLinearConstantCoeffUndeterminedCoefficients => {
                "NthLinearConstantCoeffUndeterminedCoefficients"
            }
            NthLinearEulerEqNonhomogeneousUndeterminedCoefficients => {
                "NthLinearEulerEqNonhomogeneousUndeterminedCoefficients"
            }
            Separable => "Separable",
            FirstExact => "FirstExact",
            FirstLinear => "FirstLinear",
            Bernoulli => "Bernoulli",
            RiccatiSpecial => "RiccatiSpecial",
            RationalRiccati => "RationalRiccati",
            HomogeneousCoeffBest => "HomogeneousCoeffBest",
            HomogeneousCoeffSubsIndepDivDep => "HomogeneousCoeffSubsIndepDivDep",
            HomogeneousCoeffSubsDepDivIndep => "HomogeneousCoeffSubsDepDivIndep",
            AlmostLinear => "AlmostLinear",
            LinearCoefficients => "LinearCoefficients",
            SeparableReduced => "SeparableReduced",
            NthLinearConstantCoeffVariationOfParameters => {
                "NthLinearConstantCoeffVariationOfParameters"
            }
            NthLinearEulerEqNonhomogeneousVariationOfParameters => {
                "NthLinearEulerEqNonhomogeneousVariationOfParameters"
            }
            Liouville => "Liouville",
            SecondLinearAiry => "SecondLinearAiry",
            SecondLinearBessel => "SecondLinearBessel",
            SecondLinearBesselTransform => "SecondLinearBesselTransform",
            SecondHypergeometric => "SecondHypergeometric",
            NthOrderReducible => "NthOrderReducible",
            SecondNonlinearAutonomousConserved => "SecondNonlinearAutonomousConserved",
            NthAlgebraic => "NthAlgebraic",
            LieGroup => "LieGroup",
            SecondLinearKovacic => "SecondLinearKovacic",
            SecondNonlinearReducible => "SecondNonlinearReducible",
        }
    }

    pub fn from_name(s: &str) -> Option<Hint> {
        SOLVER_MAP.iter().copied().find(|h| h.name() == s)
    }

    pub fn from_class_name(s: &str) -> Option<Hint> {
        SOLVER_MAP.iter().copied().find(|h| h.class_name() == s)
    }

    /// `has_integral`: whether the hint has an `_Integral` variant.
    pub fn has_integral(self) -> bool {
        matches!(
            self,
            NthAlgebraic
                | FirstExact
                | FirstLinear
                | AlmostLinear
                | Bernoulli
                | SecondNonlinearAutonomousConserved
                | Liouville
                | Separable
                | SeparableReduced
                | HomogeneousCoeffSubsDepDivIndep
                | HomogeneousCoeffSubsIndepDivDep
                | LinearCoefficients
                | SecondHypergeometric
                | NthLinearConstantCoeffVariationOfParameters
                | NthLinearEulerEqNonhomogeneousVariationOfParameters
        )
    }

    /// The `order` class attribute: the ODE orders the solver accepts.
    pub fn orders(self) -> Option<&'static [usize]> {
        match self {
            FirstExact
            | FirstLinear
            | AlmostLinear
            | Bernoulli
            | RiccatiSpecial
            | RationalRiccati
            | Separable
            | SeparableReduced
            | HomogeneousCoeffSubsDepDivIndep
            | HomogeneousCoeffSubsIndepDivDep
            | HomogeneousCoeffBest
            | LinearCoefficients => Some(&[1]),
            SecondNonlinearAutonomousConserved
            | Liouville
            | SecondLinearBesselTransform
            | SecondLinearKovacic
            | SecondNonlinearReducible => Some(&[2]),
            _ => None,
        }
    }
}
