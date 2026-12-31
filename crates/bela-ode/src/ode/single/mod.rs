//! The single-ODE solvers of `sympy/solvers/ode/single.py`: each hint's
//! `_matches` (here [`try_match`]) and `_get_general_solution` (here
//! [`general_solution`]).
#[allow(unused_imports)]
use crate::prelude::*;

mod algebraic;
pub(crate) use algebraic::clear_memo;
mod first_order;
mod homogeneous;
mod linear;
mod second_order;

pub use homogeneous::{homogeneous_order, linear_coeff_match};

use super::hints::Hint;
use super::problem::{LinearCoeffs, OdeProblem};
use super::util::*;
use crate::Result;
use crate::expr::{Expr, Node};

/// What a solver's `_matches` found, used by `_get_general_solution`.
#[derive(Clone, Debug)]
pub enum Matched {
    /// The values of the pattern's wilds (`wilds_match()`), in order.
    Wilds(Vec<Expr>),
    /// `nth_algebraic`'s solutions.
    Solutions(Vec<Expr>),
    /// `factorable`'s equations.
    Equations(Vec<Expr>),
    /// Factoring removed only units; solve the unsplit equation directly.
    Unsplit(Expr),
    AlmostLinear {
        ly: Expr,
        ax: Expr,
        bx: Expr,
        cx: Expr,
    },
    Liouville {
        g: Expr,
        h: Expr,
        y: Expr,
    },
    /// `separable` (and `separable_reduced`): the parts of the two
    /// coefficients per variable (`[x, y, coeff]`), the dummy `y` and the
    /// expression substituted for it.
    Separable {
        m1: [Expr; 3],
        m2: [Expr; 3],
        y: Expr,
        fx: Expr,
    },
    /// The homogeneous-coefficient hints and `linear_coefficients`.
    Homogeneous {
        d: Expr,
        e: Expr,
        y: Expr,
        u: Expr,
        xarg: Expr,
        yarg: Expr,
    },
    Reducible {
        smallest: usize,
    },
    Linear(LinearCoeffs),
    Undetermined {
        r: LinearCoeffs,
        trialset: Vec<Expr>,
    },
    Bessel {
        n: Expr,
        a4: Expr,
        c4: Expr,
        d4: Expr,
        b4: Expr,
    },
    BesselTransform {
        amplitude: Expr,
        exponent: Expr,
    },
    Airy {
        b: Expr,
        m: Expr,
        forcing: Expr,
    },
    Hypergeometric(super::hypergeometric::Match2F1),
    Lie(super::lie_group::LieMatch),
    /// Two independent solutions and a particular one.
    Kovacic {
        values: [Expr; 2],
        particular: Option<Expr>,
    },
    /// A nonlinear equation of the second order that a group reduces.
    Reduction,
}

/// `solver.matches()`.
pub fn try_match(p: &OdeProblem, hint: Hint) -> Result<Option<Matched>> {
    if let Some(orders) = hint.orders() {
        if !orders.contains(&p.order()) {
            return Ok(None);
        }
    }
    use Hint::*;
    match hint {
        FirstExact
        | FirstLinear
        | AlmostLinear
        | Bernoulli
        | RiccatiSpecial
        | Separable
        | SeparableReduced
        | SecondNonlinearAutonomousConserved
        | Liouville => first_order::pattern_match(p, hint),
        RationalRiccati => super::riccati::rational_riccati_match(p),
        HomogeneousCoeffBest
        | HomogeneousCoeffSubsIndepDivDep
        | HomogeneousCoeffSubsDepDivIndep
        | LinearCoefficients => first_order::pattern_match(p, hint),
        NthAlgebraic => algebraic::nth_algebraic_match(p),
        Factorable => algebraic::factorable_match(p),
        NthOrderReducible => algebraic::reducible_match(p),
        NthLinearConstantCoeffHomogeneous
        | NthLinearConstantCoeffVariationOfParameters
        | NthLinearConstantCoeffUndeterminedCoefficients
        | NthLinearEulerEqHomogeneous
        | NthLinearEulerEqNonhomogeneousVariationOfParameters
        | NthLinearEulerEqNonhomogeneousUndeterminedCoefficients => linear::linear_match(p, hint),
        SecondLinearBessel => second_order::bessel_match(p),
        SecondLinearBesselTransform => second_order::bessel_transform_match(p),
        SecondLinearAiry => second_order::airy_match(p),
        SecondHypergeometric => super::hypergeometric::hypergeometric_match(p),
        LieGroup => super::lie_group::lie_group_match(p),
        SecondLinearKovacic => super::kovacic::kovacic_match(p),
        SecondNonlinearReducible => super::reduction::reduction_match(p),
    }
}

/// `solver.get_general_solution(simplify=simplify_flag)` for a match.
pub fn general_solution(
    p: &OdeProblem,
    hint: Hint,
    m: &Matched,
    simplify_flag: bool,
) -> Result<Vec<Expr>> {
    general_solution_for_hint(p, hint, m, simplify_flag, false)
}

pub(super) fn general_solution_for_hint(
    p: &OdeProblem,
    hint: Hint,
    m: &Matched,
    simplify_flag: bool,
    integral_hint: bool,
) -> Result<Vec<Expr>> {
    use Hint::*;
    match hint {
        FirstExact
        | FirstLinear
        | AlmostLinear
        | Bernoulli
        | RiccatiSpecial
        | Separable
        | SeparableReduced
        | SecondNonlinearAutonomousConserved
        | Liouville => first_order::solution(p, hint, m, integral_hint),
        RationalRiccati => super::riccati::rational_riccati_solution(p, m),
        HomogeneousCoeffBest
        | HomogeneousCoeffSubsIndepDivDep
        | HomogeneousCoeffSubsDepDivIndep
        | LinearCoefficients => homogeneous::solution(p, hint, m, simplify_flag),
        NthAlgebraic | Factorable | NthOrderReducible => algebraic::solution(p, hint, m),
        NthLinearConstantCoeffHomogeneous
        | NthLinearConstantCoeffVariationOfParameters
        | NthLinearConstantCoeffUndeterminedCoefficients
        | NthLinearEulerEqHomogeneous
        | NthLinearEulerEqNonhomogeneousVariationOfParameters
        | NthLinearEulerEqNonhomogeneousUndeterminedCoefficients => {
            linear::solution(p, hint, m, simplify_flag)
        }
        SecondLinearBessel => second_order::bessel_solution(p, m),
        SecondLinearBesselTransform => second_order::bessel_transform_solution(p, m),
        SecondLinearAiry => second_order::airy_solution(p, m),
        SecondHypergeometric => super::hypergeometric::hypergeometric_solution(p, m),
        LieGroup => super::lie_group::lie_group_solution(p, m),
        SecondLinearKovacic => super::kovacic::kovacic_solution(p, m),
        SecondNonlinearReducible => super::reduction::reduction_solution(p),
    }
}

/// Whether `e` contains a `Wild`.
pub(crate) fn has_wild(e: &Expr) -> bool {
    has_where(e, |n| matches!(n.node(), Node::Symbol(s) if s.is_wild()))
}
