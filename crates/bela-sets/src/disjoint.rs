//! `DisjointUnion` (`sympy/sets/sets.py`).
//!
//! Copyright (c) SymPy Development Team, BSD-3-Clause (ported code).
#[allow(unused_imports)]
use crate::prelude::*;

use super::is_set;
use crate::error::{Error, Result};
use crate::expr::{Compound, Expr, Node};
use crate::number::Number;

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub trait DisjointContext {
    /// `DisjointUnion(*sets)`.
    fn disjoint_union(&self, sets: Vec<Expr>) -> Result<Expr>;
    /// `DisjointUnion._eval_rewrite_as_Union`.
    fn disjoint_union_as_union(&self, d: &Expr) -> Result<Expr>;
}

impl DisjointContext for crate::Context {
    fn disjoint_union(&self, sets: Vec<Expr>) -> Result<Expr> {
        crate::install();
        self.check_all(&sets)?;
        if let Some(s) = sets.iter().find(|s| !is_set(s)) {
            return Err(Error::Type(format!(
                "Invalid input: '{s}', input args                     to DisjointUnion must be Sets"
            )));
        }
        Ok(self.set_raw(Compound::DisjointUnion, sets))
    }
    fn disjoint_union_as_union(&self, d: &Expr) -> Result<Expr> {
        crate::install();
        let mut dj = self.empty_set();
        for (index, s) in d.args().iter().enumerate() {
            let tag = self.finite_set(vec![self.int(index as i64)], true)?;
            let cross = self.product_set(vec![s.clone(), tag])?;
            dj = self.union2(&dj, &cross)?;
        }
        Ok(dj)
    }
}

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub(crate) trait DisjointContextInternal {
    /// `DisjointUnion._contains(element)`.
    fn disjoint_union_contains(&self, d: &Expr, e: &Expr) -> Result<Option<Expr>>;
}

impl DisjointContextInternal for crate::Context {
    fn disjoint_union_contains(&self, d: &Expr, e: &Expr) -> Result<Option<Expr>> {
        crate::install();
        let Node::Compound(Compound::Tuple, t) = e.node() else {
            return Ok(Some(self.boolean(false)));
        };
        if t.len() != 2 {
            return Ok(Some(self.boolean(false)));
        }
        let Some(Number::Integer(i)) = t[1].as_number() else {
            return Ok(Some(self.boolean(false)));
        };
        let n = d.args().len();
        match i.to_i64() {
            Some(k) if k >= 0 && (k as usize) < n => {
                self.set_contains_raw(&d.args()[k as usize], &t[0])
            }
            _ => Ok(Some(self.boolean(false))),
        }
    }
}
