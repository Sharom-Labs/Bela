//! The parametric Risch differential equation `Dy + f*y == Sum(ci*gi)`
//! and the problems that reduce to it (`sympy/integrals/prde.py`):
//!
//! - [`denom`]: the normal and special parts of the denominator;
//! - [`constraints`]: the linear constraints on the constants and
//!   `constant_system`;
//! - [`poly`]: the polynomial equation (`prde_spde`, no cancellation, the
//!   Liouvillian cancellation case) and `param_poly_rischDE`;
//! - [`param`] has `param_rischDE`;
//! - [`limited`]: limited integration;
//! - [`logderiv`]: the parametric logarithmic derivative problem and
//!   `is_log_deriv_k_t_radical_in_field`;
//! - [`radical`]: the same without a heuristic, for several elements;
//! - [`relations`]: linear relations over the rational numbers;
//! - [`structure`]: the structure theorems (`is_deriv_k`,
//!   `is_log_deriv_k_t_radical`).
//!
//! Matrices are `PolyMatrix`es over `k[t]`.
//!
//! Ported from SymPy 1.14, Copyright (c) SymPy Development Team,
//! BSD-3-Clause.
#[allow(unused_imports)]
use crate::prelude::*;
use bela_polytools::prelude::PolymatrixContext as _;
#[allow(unused_imports)]
use bela_polytools::prelude::*;

pub mod constraints;
pub mod denom;
pub mod limited;
pub mod logderiv;
pub mod param;
pub mod poly;
pub(crate) mod radical;
mod relations;
pub mod structure;

pub(crate) use relations::{rational, rational_value};

use crate::error::Result;
use crate::expr::{Context, Expr};
use bela_polytools::poly::Poly;
use bela_polytools::polymatrix::PolyMatrix;

/// `PolyMatrix(rows, cols, lambda i, j: f(i, j), *gens)` of expressions.
pub(crate) fn matrix_fn(
    c: &Context,
    rows: usize,
    cols: usize,
    f: impl Fn(usize, usize) -> Expr,
    gens: &[Expr],
) -> Result<PolyMatrix> {
    let mut items = vec![];
    for i in 0..rows {
        for j in 0..cols {
            items.push(f(i, j));
        }
    }
    c.pm_from_exprs(rows, cols, &items, gens)
}

/// `Matrix([[p1, p2, ...]])`: one row of polys (with `gens` used only
/// when it is empty).
pub(crate) fn row_of_polys(c: &Context, ps: &[Poly], gens: &[Expr]) -> Result<PolyMatrix> {
    if ps.is_empty() {
        return c.pm_from_exprs(1, 0, &[], gens);
    }
    c.pm_from_polys(1, ps.len(), ps)
}

/// `first.row_join(parts[0]).row_join(parts[1])...` in one pass: copying
/// the growing matrix once per part is quadratic in the number of columns,
/// and these joins reach hundreds of single-column parts. Parts over other
/// generators or domains go through `row_join`'s unification as before.
pub(crate) fn row_join_all(
    c: &Context,
    first: PolyMatrix,
    parts: &[PolyMatrix],
) -> Result<PolyMatrix> {
    let same = |m: &PolyMatrix| m.rows == first.rows && m.gens == first.gens && m.dom == first.dom;
    if !parts.iter().all(same) {
        let mut out = first;
        for p in parts {
            out = c.pm_row_join(&out, p)?;
        }
        return Ok(out);
    }
    let cols = first.cols + parts.iter().map(|p| p.cols).sum::<usize>();
    let mut data = Vec::with_capacity(first.rows * cols);
    for i in 0..first.rows {
        data.extend_from_slice(&first.data[i * first.cols..(i + 1) * first.cols]);
        for p in parts {
            data.extend_from_slice(&p.data[i * p.cols..(i + 1) * p.cols]);
        }
    }
    Ok(PolyMatrix {
        cols,
        data,
        ..first
    })
}
