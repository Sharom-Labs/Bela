//! The structural predicates of explicit matrices: `is_zero_matrix`,
//! `is_symmetric`, `is_hermitian`, `is_upper`, `is_echelon`, ...
//! (`sympy/matrices/matrixbase.py`). Symmetry checks use the default simplify
//! kernel when requested; Hermitian checks simplify unresolved differences.
//!
//! Ported from SymPy 1.14, Copyright (c) SymPy Development Team,
//! BSD-3-Clause.
#[allow(unused_imports)]
use crate::prelude::*;

use super::{Matrix, stored};
use crate::assume::{Fact, ask, fuzzy_and};
use crate::expr::{Expr, Func};

/// A structural predicate, by its SymPy name.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Structure {
    ZeroMatrix,
    Symmetric { simplify: bool },
    AntiSymmetric { simplify: bool },
    Hermitian,
    Diagonal,
    Upper,
    Lower,
    UpperHessenberg,
    LowerHessenberg,
    Echelon,
    WeaklyDiagonallyDominant,
    StronglyDiagonallyDominant,
}

impl Structure {
    pub fn from_name(name: &str, simplify: bool) -> Option<Structure> {
        Some(match name {
            "is_zero_matrix" => Structure::ZeroMatrix,
            "is_symmetric" => Structure::Symmetric { simplify },
            "is_anti_symmetric" => Structure::AntiSymmetric { simplify },
            "is_hermitian" => Structure::Hermitian,
            "is_diagonal" => Structure::Diagonal,
            "is_upper" => Structure::Upper,
            "is_lower" => Structure::Lower,
            "is_upper_hessenberg" => Structure::UpperHessenberg,
            "is_lower_hessenberg" => Structure::LowerHessenberg,
            "is_echelon" => Structure::Echelon,
            "is_weakly_diagonally_dominant" => Structure::WeaklyDiagonallyDominant,
            "is_strongly_diagonally_dominant" => Structure::StronglyDiagonallyDominant,
            _ => return None,
        })
    }
}

fn is_zero(e: &Expr) -> Option<bool> {
    ask(e, Fact::Zero)
}

/// The stored entries with their positions (`iter_items`).
fn items(m: &Matrix) -> impl Iterator<Item = (usize, usize, &Expr)> {
    m.data
        .iter()
        .enumerate()
        .filter(|(_, v)| stored(v))
        .map(move |(k, v)| (k / m.cols, k % m.cols, v))
}

/// `_is_echelon` of the submatrix from row `r0` and column `c0`.
fn echelon(m: &Matrix, r0: usize, c0: usize) -> bool {
    if r0 >= m.rows || c0 >= m.cols {
        return true;
    }
    let truthy = |e: &Expr| is_zero(e).unwrap_or(false);
    let zeros_below = (r0 + 1..m.rows).all(|i| truthy(m.get(i, c0)));
    if truthy(m.get(r0, c0)) {
        zeros_below && echelon(m, r0, c0 + 1)
    } else {
        zeros_below && echelon(m, r0 + 1, c0 + 1)
    }
}

#[cfg(test)]
#[path = "predicates/tests.rs"]
mod tests;

#[cfg(test)]
#[path = "predicates/callback_tests.rs"]
mod callback_tests;

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub trait PredicatesContext {
    /// Dense symmetry's observable map/cache/zero-probe protocol. The host
    /// reports whether each mapped (sympified) image is a stored zero.
    fn matrix_symmetric_with(
        &self,
        m: &Matrix,
        f: impl FnMut(&Expr) -> crate::Result<bool>,
    ) -> crate::Result<bool>;
    /// Sparse symmetry maps stored positions once, without caching or probing
    /// zero. All callbacks run before testing whether any image remains stored.
    fn matrix_symmetric_sparse_with(
        &self,
        m: &Matrix,
        f: impl FnMut(&Expr) -> crate::Result<bool>,
    ) -> crate::Result<bool>;
    /// Anti-symmetry short-circuits on False but visits later positions after
    /// unknowns. Read entries live, outside the host callback's storage locks.
    fn matrix_anti_symmetric_with(
        &self,
        m: &Matrix,
        read: impl FnMut(usize, usize) -> crate::Result<Expr>,
        f: impl FnMut(&Expr) -> crate::Result<Option<bool>>,
    ) -> crate::Result<Option<bool>>;
    /// The predicate `p` of `m`.
    fn matrix_structure(&self, m: &Matrix, p: Structure) -> Option<bool>;
}

impl PredicatesContext for crate::Context {
    fn matrix_symmetric_with(
        &self,
        m: &Matrix,
        f: impl FnMut(&Expr) -> crate::Result<bool>,
    ) -> crate::Result<bool> {
        if m.rows != m.cols {
            return Ok(false);
        }
        let diff = self.matrix_add(m, &self.matrix_neg(&m.transpose()));
        Ok(diff
            .map_callback(self, None, f)?
            .into_iter()
            .all(|zero| zero))
    }
    fn matrix_symmetric_sparse_with(
        &self,
        m: &Matrix,
        mut f: impl FnMut(&Expr) -> crate::Result<bool>,
    ) -> crate::Result<bool> {
        if m.rows != m.cols {
            return Ok(false);
        }
        let diff = self.matrix_add(m, &self.matrix_neg(&m.transpose()));
        let mut answer = true;
        for (_, _, entry) in items(&diff) {
            answer &= f(entry)?;
        }
        Ok(answer)
    }
    fn matrix_anti_symmetric_with(
        &self,
        m: &Matrix,
        mut read: impl FnMut(usize, usize) -> crate::Result<Expr>,
        mut f: impl FnMut(&Expr) -> crate::Result<Option<bool>>,
    ) -> crate::Result<Option<bool>> {
        if m.rows != m.cols {
            return Ok(Some(false));
        }
        let mut answer = Some(true);
        for (i, j, _) in items(m) {
            let (left, right) = (read(i, j)?, read(j, i)?);
            if [&left, &right]
                .iter()
                .any(|e| matches!(e.node(), crate::Node::Special(s) if s.is_boolean()))
            {
                return Err(crate::Error::Type(
                    "BooleanAtom not allowed in this context.".into(),
                ));
            }
            let sum = self.op_add(&left, &right);
            if let Some(error) = crate::take_pending_error() {
                return Err(error);
            }
            match f(&sum)? {
                Some(false) => return Ok(Some(false)),
                None => answer = None,
                Some(true) => {}
            }
        }
        Ok(answer)
    }
    fn matrix_structure(&self, m: &Matrix, p: Structure) -> Option<bool> {
        let square = m.rows == m.cols;
        match p {
            Structure::ZeroMatrix => {
                let mut rv = Some(true);
                for v in m.data.iter().filter(|v| stored(v)) {
                    match is_zero(v) {
                        None => rv = None,
                        Some(false) => return Some(false),
                        Some(true) => {}
                    }
                }
                rv
            }
            Structure::Symmetric { simplify } => {
                if !square {
                    return Some(false);
                }
                // `self - self.T` is `self + (-self.T)`.
                let diff = self.matrix_add(m, &self.matrix_neg(&m.transpose()));
                let diff = if simplify {
                    match diff.applyfunc(self, |entry| self.simplify(entry, Default::default())) {
                        Ok(diff) => diff,
                        Err(error) => {
                            crate::build::defer_error(error);
                            return None;
                        }
                    }
                } else {
                    diff
                };
                Some(!diff.data.iter().any(stored))
            }
            Structure::AntiSymmetric { simplify } => {
                if !square {
                    return Some(false);
                }
                match self.matrix_anti_symmetric_with(
                    m,
                    |i, j| Ok(m.get(i, j).clone()),
                    |entry| {
                        let image = if simplify {
                            self.simplify(entry, Default::default())?
                        } else {
                            entry.clone()
                        };
                        Ok(is_zero(&image))
                    },
                ) {
                    Ok(answer) => answer,
                    Err(error) => {
                        crate::build::defer_error(error);
                        None
                    }
                }
            }
            Structure::Hermitian => {
                if !square {
                    return Some(false);
                }
                let evaluate = || -> crate::Result<Option<bool>> {
                    let mut answer = Some(true);
                    for (i, j, _) in items(m) {
                        super::vectors::check_scalar_method(m.get(j, i), "adjoint")?;
                        if matches!(m.get(i, j).node(), crate::Node::Special(s) if s.is_boolean()) {
                            return Err(crate::Error::Type(
                                "BooleanAtom not allowed in this context.".into(),
                            ));
                        }
                        let s = self.op_sub(m.get(i, j), &self.adjoint_(m.get(j, i)));
                        if let Some(error) = crate::take_pending_error() {
                            return Err(error);
                        }
                        let expanded = self.expand_(&s);
                        let zero = match is_zero(&expanded) {
                            known @ Some(_) => known,
                            None => is_zero(&self.simplify(&expanded, Default::default())?),
                        };
                        match zero {
                            Some(false) => return Ok(Some(false)),
                            None => answer = None,
                            Some(true) => {}
                        }
                    }
                    Ok(answer)
                };
                match evaluate() {
                    Ok(answer) => answer,
                    Err(error) => {
                        crate::build::defer_error(error);
                        None
                    }
                }
            }
            Structure::Diagonal => fuzzy_and(
                items(m)
                    .filter(|(i, j, _)| i != j)
                    .map(|(_, _, entry)| is_zero(entry)),
            ),
            Structure::Upper => Some(
                (1..m.rows).all(|i| (0..i.min(m.cols)).all(|j| is_zero(m.get(i, j)) == Some(true))),
            ),
            Structure::Lower => Some(
                (0..m.rows).all(|i| (i + 1..m.cols).all(|j| is_zero(m.get(i, j)) == Some(true))),
            ),
            Structure::UpperHessenberg => Some(
                items(m)
                    .filter(|(i, j, _)| *i > j + 1)
                    .all(|(_, _, v)| is_zero(v) == Some(true)),
            ),
            Structure::LowerHessenberg => Some(
                items(m)
                    .filter(|(i, j, _)| i + 1 < *j)
                    .all(|(_, _, v)| is_zero(v) == Some(true)),
            ),
            Structure::Echelon => Some(echelon(m, 0, 0)),
            Structure::WeaklyDiagonallyDominant | Structure::StronglyDiagonallyDominant => {
                if !square {
                    return Some(false);
                }
                let fact = if p == Structure::WeaklyDiagonallyDominant {
                    Fact::Nonnegative
                } else {
                    Fact::Positive
                };
                let abs = |e: &Expr| self.func_(Func::Abs, vec![e.clone()]);
                fuzzy_and((0..m.rows).map(|i| {
                    let mut s = self.zero();
                    for j in 0..m.cols {
                        if i != j {
                            s = self.op_add(&s, &abs(m.get(i, j)));
                        }
                    }
                    ask(&self.op_sub(&abs(m.get(i, i)), &s), fact)
                }))
            }
        }
    }
}
