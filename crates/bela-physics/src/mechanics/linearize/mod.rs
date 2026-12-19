//! `sympy.physics.mechanics.linearize.Linearizer`: the permutation,
//! block and coefficient matrices and `linearize`, in the order of
//! SymPy's code (so the same expressions are built).
//!
//! The linear solver, `msubs` of the operating point and `simplify` run
//! over a [`Linear`] implementation: the Python bindings call the
//! `Linearizer`'s `linear_solver` and the module's `msubs`;
//! [`NativeLinear`] is the engine's own (LU solve, native `msubs`).
#[allow(unused_imports)]
use crate::prelude::*;
#[allow(unused_imports)]
use bela_matrix::prelude::*;
mod evaluate;
mod ops;
mod setup;

use super::msubs::msubs_native_many;
use crate::hash::ExprMap;
use crate::matrix_data::Matrix;
use crate::{Context, Error, Expr, Result};

pub use evaluate::{Inputs, linearize, linearize_native};
pub use ops::{add, mul, stack, sub, zeros};
pub use setup::{
    BLOCK_NAMES, Partition, Perms, System, blocks, coefficients, permutation_matrix, permutations,
    time_derivatives,
};

/// The steps of `linearize` the caller provides.
pub trait Linear {
    /// The caller's error, which carries the engine's.
    type Err: From<Error>;
    /// `linear_solver(a, b)`.
    fn solve(&mut self, a: &Matrix, b: &Matrix) -> std::result::Result<Matrix, Self::Err>;
    /// `msubs(m, op_point)`.
    fn msubs(&mut self, m: &Matrix) -> std::result::Result<Matrix, Self::Err>;
    /// `m.simplify()`, in place.
    fn simplify(&mut self, m: &Matrix) -> std::result::Result<Matrix, Self::Err>;
}

/// The engine's own [`Linear`]: `LUsolve`, `msubs` of a substitution
/// dict, entrywise `simplify`.
pub struct NativeLinear<'a> {
    pub context: &'a Context,
    pub op_point: ExprMap<Expr>,
}

impl Linear for NativeLinear<'_> {
    type Err = Error;
    fn solve(&mut self, a: &Matrix, b: &Matrix) -> Result<Matrix> {
        Ok(self.context.matrix_lu_solve(a, b)?)
    }
    fn msubs(&mut self, m: &Matrix) -> Result<Matrix> {
        let data = msubs_native_many(&m.data, &self.op_point)?;
        Ok(Matrix::new(m.rows, m.cols, data))
    }
    fn simplify(&mut self, m: &Matrix) -> Result<Matrix> {
        let data = m
            .data
            .iter()
            .map(|e| self.context.simplify(e, Default::default()))
            .collect::<Result<Vec<_>>>()?;
        Ok(Matrix::new(m.rows, m.cols, data))
    }
}

/// `_dims`: the numbers of configuration constraints `l`, motion
/// constraints `m`, coordinates `n`, speeds `o`, specified quantities `s`
/// and multipliers `k`.
#[derive(Clone, Copy, Debug)]
pub struct Dims {
    pub l: i64,
    pub m: i64,
    pub n: i64,
    pub o: i64,
    pub s: i64,
    pub k: i64,
}
