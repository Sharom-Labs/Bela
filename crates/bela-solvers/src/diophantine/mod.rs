//! Diophantine equations, ported from `sympy/solvers/diophantine/diophantine.py`:
//! `diophantine`, `diop_solve`, `classify_diop`, the equation types'
//! solvers (linear, binary quadratic with the generalized Pell equation,
//! homogeneous ternary quadratic, general Pythagorean, sums of squares and
//! of even powers) and the number-theoretic helpers they use.
//!
//! Copyright (c) SymPy Development Team, BSD-3-Clause (ported code).
#[allow(unused_imports)]
use crate::prelude::*;

pub mod classify;
pub mod descent;
pub mod driver;
pub mod general;
pub mod linear;
pub mod numbers;
pub mod pell;
pub mod power;
mod pyset;
pub mod quadratic;
pub mod solutions;
pub mod ternary;

pub use classify::{Coeffs, DiopEq, DiopType};
pub use quadratic::{find_dn_coeffs, transformation_to_dn_coeffs};
pub use solutions::SolutionSet;

use num_bigint::BigInt;
use num_traits::One as _;

use crate::error::{Error, Result};
use crate::expr::Expr;

/// A `limit` argument: SymPy's default for the type, a number, or `oo`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Limit {
    Default,
    Finite(BigInt),
    Infinite,
}

impl Limit {
    /// `limit < 1`.
    fn below_one(&self) -> bool {
        match self {
            Limit::Default | Limit::Infinite => false,
            Limit::Finite(l) => *l < BigInt::one(),
        }
    }

    /// The default `limit=1` of the sum solvers.
    fn or_one(self) -> Limit {
        match self {
            Limit::Default => Limit::Finite(BigInt::one()),
            l => l,
        }
    }
}

/// What `diop_solve` returns: a tuple (possibly with `None`) or a set of
/// tuples.
#[derive(Clone, Debug)]
pub enum DiopSolution {
    Tuple(Vec<Option<Expr>>),
    Set(Vec<Vec<Expr>>),
}

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub trait DiophantineContext {
    /// `type(eq).solve(parameters, limit)` for the instance `d`.
    fn diop_type_solve(
        &self,
        d: &DiopEq,
        t: DiopType,
        parameters: Option<&[Expr]>,
        limit: Limit,
    ) -> Result<SolutionSet>;
    /// `diop_solve(eq, param)`.
    fn diop_solve(&self, eq: &Expr, param: Option<&Expr>) -> Result<DiopSolution>;
}

impl DiophantineContext for crate::Context {
    fn diop_type_solve(
        &self,
        d: &DiopEq,
        t: DiopType,
        parameters: Option<&[Expr]>,
        limit: Limit,
    ) -> Result<SolutionSet> {
        use DiopType as T;
        if matches!(
            t,
            T::InhomogeneousTernaryQuadratic
                | T::InhomogeneousGeneralQuadratic
                | T::HomogeneousGeneralQuadratic
                | T::CubicThue
        ) {
            return Err(Error::NotImplemented(format!(
                "No solver has been written for {}.",
                t.name()
            )));
        }
        let params = self.diop_pre_solve(d, t, parameters)?;
        match t {
            T::Linear => self.diop_solve_linear(d, &params),
            T::Univariate => self.diop_solve_univariate(d, &params),
            T::BinaryQuadratic => self.diop_solve_binary_quadratic(d, &params, parameters),
            T::HomogeneousTernaryQuadraticNormal => self.diop_solve_ternary_normal(d, &params),
            T::HomogeneousTernaryQuadratic => self.diop_solve_ternary(d, &params),
            T::GeneralSumOfSquares => self.diop_solve_sum_of_squares(d, &params, &limit.or_one()),
            T::GeneralPythagorean => self.diop_solve_pythagorean(d, &params),
            T::GeneralSumOfEvenPowers => self.diop_solve_even_powers(d, &params, &limit.or_one()),
            _ => unreachable!("handled above"),
        }
    }
    fn diop_solve(&self, eq: &Expr, param: Option<&Expr>) -> Result<DiopSolution> {
        use DiopType as T;
        let (t, _) = self.classify_diop(eq)?;
        let tuple = |r: Option<Vec<Option<Expr>>>| DiopSolution::Tuple(r.unwrap_or_default());
        let set = |r: Option<Vec<Vec<Expr>>>| DiopSolution::Set(r.unwrap_or_default());
        Ok(match t {
            T::Linear => tuple(self.diop_linear(eq, param)?),
            T::BinaryQuadratic => set(self.diop_quadratic(eq, param)?),
            T::HomogeneousTernaryQuadratic => tuple(self.diop_ternary_quadratic(eq, true, false)?),
            T::HomogeneousTernaryQuadraticNormal => {
                tuple(self.diop_ternary_quadratic(eq, true, true)?)
            }
            T::GeneralPythagorean => tuple(
                self.diop_general_pythagorean(eq, param)?
                    .map(|v| v.into_iter().map(Some).collect()),
            ),
            T::Univariate => set(self
                .diop_univariate(eq)?
                .map(|v| v.into_iter().map(|i| vec![i]).collect())),
            T::GeneralSumOfSquares => set(self.diop_general_sum(eq, Limit::Infinite, false)?),
            T::GeneralSumOfEvenPowers => set(self.diop_general_sum(eq, Limit::Infinite, true)?),
            _ => {
                return Err(Error::NotImplemented(format!(
                    "No solver has been written for {}.",
                    t.name()
                )));
            }
        })
    }
}
