//! Definiteness as SymPy decides it (`sympy/matrices/eigen.py`): of
//! `M` when it is Hermitian, else of `M + M.H`; first from the signs of
//! the diagonal and diagonal dominance, then by Gaussian elimination
//! (definite) or a pivoted Cholesky factorization (semidefinite).
#[allow(unused_imports)]
use crate::prelude::*;

use super::{MResult, Matrix, Structure, ZeroTest};
use crate::assume::{Fact, ask};

/// SymPy's `fuzzy_and`.
fn fuzzy_and(xs: impl IntoIterator<Item = Option<bool>>) -> Option<bool> {
    let mut rv = Some(true);
    for x in xs {
        match x {
            Some(false) => return Some(false),
            None => rv = None,
            _ => {}
        }
    }
    rv
}

/// SymPy's `fuzzy_or`.
fn fuzzy_or(xs: impl IntoIterator<Item = Option<bool>>) -> Option<bool> {
    let mut rv = Some(false);
    for x in xs {
        match x {
            Some(true) => return Some(true),
            None => rv = None,
            _ => {}
        }
    }
    rv
}

/// Which definiteness `M.is_..._definite` asks.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Definiteness {
    PositiveDefinite,
    PositiveSemidefinite,
    NegativeDefinite,
    NegativeSemidefinite,
    Indefinite,
}

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub trait DefiniteContext {
    /// `M.is_positive_definite`, `M.is_negative_semidefinite`, ...
    fn matrix_definiteness(&self, m: &Matrix, d: Definiteness) -> MResult<Option<bool>>;
    /// `_is_positive_semidefinite_cholesky(M)`: by the pivoted Cholesky
    /// factorization alone.
    fn matrix_positive_semidefinite_cholesky(&self, m: &Matrix) -> MResult<Option<bool>>;
}

impl DefiniteContext for crate::Context {
    fn matrix_definiteness(&self, m: &Matrix, d: Definiteness) -> MResult<Option<bool>> {
        match d {
            Definiteness::PositiveDefinite => self.positive_definite(m),
            Definiteness::PositiveSemidefinite => self.positive_semidefinite(m),
            Definiteness::NegativeDefinite => self.positive_definite(&self.matrix_neg(m)),
            Definiteness::NegativeSemidefinite => self.positive_semidefinite(&self.matrix_neg(m)),
            Definiteness::Indefinite => self.indefinite(m),
        }
    }
    fn matrix_positive_semidefinite_cholesky(&self, m: &Matrix) -> MResult<Option<bool>> {
        self.positive_semidefinite_cholesky(m.clone())
    }
}

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub(crate) trait DefiniteContextInternal {
    /// `M`, or `M + M.H` when `M` isn't Hermitian; `None` for a matrix that
    /// isn't square (definite in no sense).
    fn hermitian_part(&self, m: &Matrix) -> MResult<Option<Matrix>>;
    /// `M._fuzzy_positive_definite()`.
    fn fuzzy_positive_definite(&self, m: &Matrix) -> Option<bool>;
    /// `M._fuzzy_positive_semidefinite()`.
    fn fuzzy_positive_semidefinite(&self, m: &Matrix) -> Option<bool>;
    fn positive_definite(&self, m: &Matrix) -> MResult<Option<bool>>;
    fn positive_semidefinite(&self, m: &Matrix) -> MResult<Option<bool>>;
    /// `M._is_positive_semidefinite_cholesky()`.
    fn positive_semidefinite_cholesky(&self, m: Matrix) -> MResult<Option<bool>>;
    fn indefinite(&self, m: &Matrix) -> MResult<Option<bool>>;
}

impl DefiniteContextInternal for crate::Context {
    fn hermitian_part(&self, m: &Matrix) -> MResult<Option<Matrix>> {
        if self.matrix_structure(m, Structure::Hermitian) == Some(true) {
            return Ok(Some(m.clone()));
        }
        if !m.is_square() {
            return Ok(None);
        }
        Ok(Some(self.matrix_add(m, &self.mat_h(m)?)))
    }
    fn fuzzy_positive_definite(&self, m: &Matrix) -> Option<bool> {
        let diagonals = fuzzy_and((0..m.rows).map(|i| ask(m.get(i, i), Fact::Positive)));
        if diagonals == Some(false) {
            return Some(false);
        }
        if diagonals == Some(true)
            && self.matrix_structure(m, Structure::StronglyDiagonallyDominant) == Some(true)
        {
            return Some(true);
        }
        None
    }
    fn fuzzy_positive_semidefinite(&self, m: &Matrix) -> Option<bool> {
        let diagonals = fuzzy_and((0..m.rows).map(|i| ask(m.get(i, i), Fact::Nonnegative)));
        if diagonals == Some(false) {
            return Some(false);
        }
        if diagonals == Some(true)
            && self.matrix_structure(m, Structure::WeaklyDiagonallyDominant) == Some(true)
        {
            return Some(true);
        }
        None
    }
    fn positive_definite(&self, m: &Matrix) -> MResult<Option<bool>> {
        let Some(mut m) = self.hermitian_part(m)? else {
            return Ok(Some(false));
        };
        if let Some(f) = self.fuzzy_positive_definite(&m) {
            return Ok(Some(f));
        }
        let size = m.rows;
        for i in 0..size {
            let positive = ask(m.get(i, i), Fact::Positive);
            if positive != Some(true) {
                return Ok(positive);
            }
            for j in i + 1..size {
                // M[j, i+1:] = M[i, i]*M[j, i+1:] - M[j, i]*M[i, i+1:]
                let rj = self.matrix_scalar_mul(&m.block(j, j + 1, i + 1, size), m.get(i, i), true);
                let ri = self.matrix_scalar_mul(&m.block(i, i + 1, i + 1, size), m.get(j, i), true);
                let row = self.mat_minus(&rj, &ri);
                m.set_block(self, j, i + 1, &row);
            }
        }
        Ok(Some(true))
    }
    fn positive_semidefinite(&self, m: &Matrix) -> MResult<Option<bool>> {
        let Some(m) = self.hermitian_part(m)? else {
            return Ok(Some(false));
        };
        if let Some(f) = self.fuzzy_positive_semidefinite(&m) {
            return Ok(Some(f));
        }
        self.positive_semidefinite_cholesky(m)
    }
    fn positive_semidefinite_cholesky(&self, mut m: Matrix) -> MResult<Option<bool>> {
        let n = m.rows;
        for k in 0..n {
            let diags: Vec<_> = (k..n).map(|i| m.get(i, i).clone()).collect();
            let p = self.find_reasonable_pivot(&diags, ZeroTest::IsZero);
            if p.assumed {
                return Ok(None);
            }
            let (Some(pivot), Some(value)) = (p.offset, p.value) else {
                for i in k + 1..n {
                    for j in k..m.cols {
                        match ask(m.get(i, j), Fact::Zero) {
                            None => return Ok(None),
                            Some(false) => return Ok(Some(false)),
                            _ => {}
                        }
                    }
                }
                return Ok(Some(true));
            };
            if ask(m.get(k, k), Fact::Negative) == Some(true)
                || ask(&value, Fact::Negative) == Some(true)
            {
                return Ok(Some(false));
            }
            if !(ask(m.get(k, k), Fact::Nonnegative) == Some(true)
                && ask(&value, Fact::Nonnegative) == Some(true))
            {
                return Ok(None);
            }
            if pivot > 0 {
                m.swap_cols(k, k + pivot);
                m.swap_rows(k, k + pivot);
            }
            let root = self.pow_(m.get(k, k), &self.rat(1.into(), 2.into()));
            m.setitem(self, k, k, root);
            let row = self.mat_over(&m.block(k, k + 1, k + 1, m.cols), m.get(k, k))?;
            m.set_block(self, k, k + 1, &row);
            let row = m.block(k, k + 1, k + 1, m.cols);
            let outer = self.mat_times(&self.mat_h(&row)?, &row)?;
            let rest = self.mat_minus(&m.block(k + 1, n, k + 1, m.cols), &outer);
            m.set_block(self, k + 1, k + 1, &rest);
        }
        Ok(match n {
            0 => None,
            _ => ask(m.get(n - 1, n - 1), Fact::Nonnegative),
        })
    }
    fn indefinite(&self, m: &Matrix) -> MResult<Option<bool>> {
        if self.matrix_structure(m, Structure::Hermitian) == Some(true) {
            let eigs = match self.matrix_eigenvals(
                m,
                false,
                true,
                false,
                bela_polytools::roots::RootsOpts::default(),
            )? {
                super::Eigenvals::Dict(d) => d,
                super::Eigenvals::List(_) => unreachable!("multiple=False"),
            };
            let pos = fuzzy_or(eigs.iter().map(|(x, _)| ask(x, Fact::Positive)));
            let neg = fuzzy_or(eigs.iter().map(|(x, _)| ask(x, Fact::Negative)));
            return Ok(fuzzy_and([pos, neg]));
        }
        if m.is_square() {
            return self.indefinite(&self.matrix_add(m, &self.mat_h(m)?));
        }
        Ok(Some(false))
    }
}
