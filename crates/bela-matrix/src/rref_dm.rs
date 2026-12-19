//! `_to_DM_ZZ_QQ` and `_rref_dm` (`sympy/matrices/reductions.py`): a
//! matrix of rationals is reduced as a `DomainMatrix` over `ZZ` (with the
//! fraction-free `rref_den`) or over `QQ` (`rref`, which picks the method
//! by density), in the sparse format of `M._rep`.
//!
//! Ported from SymPy 1.14. Copyright (c) SymPy Development Team,
//! BSD-3-Clause.
#[allow(unused_imports)]
use crate::prelude::*;

use super::Matrix;
use crate::expr::Node;
use crate::number::Number;
use num_rational::BigRational;
use num_traits::Zero;
use std::collections::BTreeMap;
use bela_polys::domain::{Coef, Dom};
use bela_polys::matrices::{Rep, SMat, SRow, modrref, rref};

/// The smallest side of a matrix reduced multimodularly.
const MODULAR_MIN_SIDE: usize = 8;

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub trait RrefDmContext {
    /// The reduced row echelon form and pivots of a matrix whose entries
    /// are all `Integer`/`Rational`, or `None` for any other matrix. The
    /// reduced form is unique, so only the speed depends on the method.
    fn rref_qq(&self, m: &Matrix) -> Option<(Matrix, Vec<usize>)>;
}

impl RrefDmContext for crate::Context {
    fn rref_qq(&self, m: &Matrix) -> Option<(Matrix, Vec<usize>)> {
        let q: Vec<BigRational> = m
            .data
            .iter()
            .map(|e| match e.node() {
                Node::Number(n @ (Number::Integer(_) | Number::Rational(_))) => n.to_big_rational(),
                _ => None,
            })
            .collect::<Option<_>>()?;
        if let Some(r) = self.rref_qq_modular(m, &q) {
            return Some(r);
        }
        let zz = q.iter().all(|x| x.is_integer());
        let dom = if zz { Dom::ZZ } else { Dom::QQ };
        let mut a = BTreeMap::new();
        for i in 0..m.rows {
            let row: SRow = (0..m.cols)
                .map(|j| (j, &q[i * m.cols + j]))
                .filter(|(_, x)| !x.is_zero())
                .map(|(j, x)| {
                    let c = if zz {
                        Coef::Int(x.to_integer())
                    } else {
                        Coef::Rat(x.clone())
                    };
                    (j, c)
                })
                .collect();
            if !row.is_empty() {
                a.insert(i, row);
            }
        }
        let rep = Rep::Sparse(SMat::new(a, m.rows, m.cols, dom));
        let (red, pivots) = if zz {
            // `dM.rref_den(keep_domain=False)`, then `to_field() / den`.
            let (r, den, pivots) = rref::rref_den(&rep, "auto", false).ok()?;
            let k = r.dom().clone();
            (
                r.convert_to(&k.get_field())
                    .ok()?
                    .div_scalar(&den, &k)
                    .ok()?,
                pivots,
            )
        } else {
            rref::rref(&rep, "auto").ok()?
        };
        let mut data = vec![self.zero(); m.rows * m.cols];
        for (&i, row) in &red.to_sparse().a {
            for (&j, c) in row {
                data[i * m.cols + j] = match c {
                    Coef::Int(n) => self.number_rat(BigRational::from_integer(n.clone())),
                    Coef::Rat(r) => self.number_rat(r.clone()),
                    _ => return None,
                };
            }
        }
        Some((Matrix::new(m.rows, m.cols, data), pivots))
    }
}

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub(crate) trait RrefDmContextInternal {
    /// [`Context::rref_qq`] of a dense enough matrix (at least
    /// [`MODULAR_MIN_SIDE`] rows and columns, half its entries nonzero) by
    /// multimodular elimination: the same unique form, without rational
    /// elimination's gcds of ever longer entries.
    fn rref_qq_modular(&self, m: &Matrix, q: &[BigRational]) -> Option<(Matrix, Vec<usize>)>;
}

impl RrefDmContextInternal for crate::Context {
    fn rref_qq_modular(&self, m: &Matrix, q: &[BigRational]) -> Option<(Matrix, Vec<usize>)> {
        if m.rows.min(m.cols) < MODULAR_MIN_SIDE
            || 2 * q.iter().filter(|x| !x.is_zero()).count() < m.rows * m.cols
        {
            return None;
        }
        let rows: Vec<Vec<BigRational>> = q.chunks(m.cols).map(<[_]>::to_vec).collect();
        let (red, pivots) = modrref::rref_qq_multimodular(&rows, m.cols)?;
        let mut data = vec![self.zero(); m.rows * m.cols];
        for (i, row) in red.into_iter().enumerate() {
            for (j, x) in row.into_iter().enumerate() {
                if !x.is_zero() {
                    data[i * m.cols + j] = self.number_rat(x);
                }
            }
        }
        Some((Matrix::new(m.rows, m.cols, data), pivots))
    }
}
