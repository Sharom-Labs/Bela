//! `residue(expr, x, x0)` (`sympy/series/residues.py`).
//!
//! Ported from SymPy 1.14, Copyright (c) SymPy Development Team,
//! BSD-3-Clause.
#[allow(unused_imports)]
use crate::prelude::*;

use crate::error::{Error, Result};
use crate::expr::{Expr, Node};
use crate::number::Number;
use crate::order::sympy_args;

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub trait AsymptoticResidueContext {
    /// `residue(expr, x, x0)`: the residue of `expr` at `x = x0`.
    fn asymptotic_residue(&self, expr: &Expr, x: &Expr, x0: &Expr) -> Result<Expr>;
}

impl AsymptoticResidueContext for crate::Context {
    fn asymptotic_residue(&self, expr: &Expr, x: &Expr, x0: &Expr) -> Result<Expr> {
        let mut expr = expr.clone();
        if !x0.is_zero() {
            expr = self.subs_(&expr, x, &self.add_(vec![x.clone(), x0.clone()]))?;
        }
        let zero = self.zero();
        let mut s = expr.clone();
        for n in [0, 1, 2, 4, 8, 16, 32] {
            s = self.asymptotic_nseries(&expr, Some(x), &zero, n, "+", None, &self.one())?;
            if self.get_o(&s).is_none() {
                break;
            }
            match self.asymptotic_getn(&s)? {
                Some(k) if matches!(k.as_number(), Some(v) if !v.is_negative()) => break,
                _ => {}
            }
        }
        let s = self.remove_o(&s);
        let s = match self.collect(&s, std::slice::from_ref(x), true, None)? {
            Ok(e) => e,
            Err(_) => s,
        };
        let args = match s.node() {
            Node::Add(_) => sympy_args(&s),
            _ => vec![s.clone()],
        };
        let mut res = self.zero();
        let inv_x = self.pow_(x, &self.int(-1));
        for arg in args {
            let (c, m) = self.coeff_mul_of(&arg, x);
            let ok = m.is_one()
                || m == *x
                || matches!(m.node(), Node::Pow([_, e])
                    if matches!(e.as_number(), Some(Number::Integer(_))));
            if !ok {
                return Err(Error::NotImplemented(format!(
                    "term of unexpected form: {m}"
                )));
            }
            if m == inv_x {
                res = self.add_(vec![res, c]);
            }
        }
        Ok(res)
    }
}
