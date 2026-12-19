//! MatrixSet (`sympy.matrices.expressions.sets`).
//!
//! Ported from SymPy 1.14, Copyright (c) SymPy Development Team, BSD-3-Clause.
#[allow(unused_imports)]
use crate::prelude::*;

use super::{contains::fuzzy_bool, is_set, lazy_and};
use crate::error::{Error, Result};
use crate::expr::{Compound, Expr, Node};

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub trait MatrixContext {
    /// `MatrixSet(n, m, set)` with SymPy's dimension/domain checks.
    fn matrix_set(&self, n: &Expr, m: &Expr, set: &Expr) -> Result<Expr>;
}

impl MatrixContext for crate::Context {
    fn matrix_set(&self, n: &Expr, m: &Expr, set: &Expr) -> Result<Expr> {
        crate::install();
        self.check_all([n, m, set])?;
        crate::shape::check_dim(n)?;
        crate::shape::check_dim(m)?;
        if !is_set(set) {
            return Err(Error::Type(format!("{set} should be an instance of Set.")));
        }
        Ok(self.set_raw(Compound::MatrixSet, vec![n.clone(), m.clone(), set.clone()]))
    }
}

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub(crate) trait MatrixContextInternal {
    fn matrix_set_contains(&self, set: &Expr, other: &Expr) -> Result<Option<bool>>;
}

impl MatrixContextInternal for crate::Context {
    fn matrix_set_contains(&self, set: &Expr, other: &Expr) -> Result<Option<bool>> {
        crate::install();
        if !crate::matrix_node::is_matrix(other) {
            return Err(Error::Type(format!(
                "{other} should be an instance of MatrixExpr."
            )));
        }
        let (r, c) = crate::shape::matrix_shape(other)?;
        let a = set.args();
        if r != a[0] || c != a[1] {
            let symbolic = [&r, &c, &a[0], &a[1]]
                .iter()
                .any(|x| matches!(x.node(), Node::Symbol(_)));
            return Ok(if symbolic { None } else { Some(false) });
        }
        // MatrixExpr's sequence protocol stops immediately at its first
        // IndexError when columns are symbolic. SymPy then fuzzy_ands an
        // empty iterator (True), rather than trying as_explicit().
        let Some(cols) = crate::matrix_node::as_int(&c) else {
            return Ok(Some(true));
        };
        let Some(rows) = crate::matrix_node::as_int(&r) else {
            // There is no finite sequence bound; do not fabricate membership.
            return Ok(None);
        };
        let count = rows
            .checked_mul(cols)
            .ok_or_else(|| Error::InvalidArgument("matrix size is too large".into()))?;
        lazy_and(0..count, |i| {
            let x = crate::ext::operations::of(other)
                .and_then(|f| f.getitem_flat(other, &self.int(i)))
                .unwrap_or_else(|| Err(Error::Type("object is not indexable".into())))?;
            Ok(self
                .set_contains_raw(&a[2], &x)?
                .as_ref()
                .and_then(fuzzy_bool))
        })
    }
}
