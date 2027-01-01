//! Inverting a coordinate transformation: the old coordinates in terms of
//! the new ones, by `solve` (`CoordSystem._solve_inverse`).
//!
//! Copyright (c) SymPy Development Team, BSD-3-Clause (ported code).
#[allow(unused_imports)]
use bela_solvers::prelude::*;

use super::coordsys::str_name;
use super::{Dg, value_error};
use crate::error::{Error, Result};
use crate::expr::Expr;
use crate::hash::ExprMap;

impl Dg<'_> {
    /// The solution `{s1: value}` of `sym2[i] = exprs[i]` for the symbols
    /// `sym1`: `NotImplementedError` if there is none, `ValueError` if there
    /// are several.
    pub fn solve_inverse(
        &self,
        sym1: &[Expr],
        sym2: &[Expr],
        exprs: &[Expr],
        name1: &Expr,
        name2: &Expr,
    ) -> Result<ExprMap<Expr>> {
        // Equations that can't be solved count as no solution.
        let solutions = match self.c.solve_dicts(sym1, sym2, exprs) {
            Ok(solutions) => solutions,
            Err(Error::NotImplemented(_)) => vec![],
            Err(e) => return Err(e),
        };
        let (n1, n2) = (str_name(name1)?, str_name(name2)?);
        match solutions.len() {
            0 => Err(Error::NotImplemented(format!(
                "Cannot solve inverse relation from {n1} to {n2}."
            ))),
            1 => Ok(solutions
                .into_iter()
                .next()
                .expect("one")
                .into_iter()
                .collect()),
            _ => Err(value_error(format!(
                "Obtained multiple inverse relation from {n1} to {n2}."
            ))),
        }
    }
}
