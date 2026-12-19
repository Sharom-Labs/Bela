//! `VectorMul(*args)` and `DyadicMul(*args)` (`BasisDependentMul._new`):
//! a scalar times a base vector or dyadic, kept as the factors of the
//! `Mul` SymPy builds, with the base as a commutative atom.
#[allow(unused_imports)]
use crate::prelude::*;

use super::super::{Family, class, is_extra_factor, value_error};
use crate::error::Result;
use crate::expr::{Expr, Node};
use crate::order::sympy_args;

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub trait BasisMulContext {
    /// `VectorMul(*args)` (or `DyadicMul`). Without a vector among the
    /// arguments it is `Mul(*args)`; with a sum, the sum of the products.
    fn basis_mul(&self, fam: Family, args: &[Expr]) -> Result<Expr>;
}

impl BasisMulContext for crate::Context {
    fn basis_mul(&self, fam: Family, args: &[Expr]) -> Result<Expr> {
        let mut count = 0;
        let mut measure = self.one();
        let mut zero = false;
        let mut extra = Vec::new();
        let mut expr: Option<Expr> = None;
        for arg in args {
            let k = class(arg);
            if k == Some(fam.zero()) {
                count += 1;
                zero = true;
            } else if arg.is_zero() {
                zero = true;
            } else if k == Some(fam.base()) || k == Some(fam.mul()) {
                count += 1;
                let (base, m) = self.base_and_measure(arg).expect("a base or a product");
                expr = Some(base);
                measure = self.vec_py_mul(&measure, &m)?;
            } else if k == Some(fam.add()) {
                count += 1;
                expr = Some(arg.clone());
            } else if is_extra_factor(arg) {
                extra.push(arg.clone());
            } else {
                measure = self.vec_py_mul(&measure, arg)?;
            }
        }
        if count > 1 {
            return Err(value_error("Invalid multiplication"));
        }
        if count == 0 {
            return Ok(self.mul_(args.to_vec()));
        }
        if zero {
            return Ok(self.basis_zero(fam));
        }
        let expr = expr.expect("counted");
        if class(&expr) == Some(fam.add()) {
            let terms = expr
                .args()
                .iter()
                .map(|t| self.basis_mul(fam, &[measure.clone(), t.clone()]))
                .collect::<Result<Vec<_>>>()?;
            return self.basis_add(fam, &terms);
        }
        let mut factors = vec![measure, expr.clone()];
        factors.extend(extra);
        let product = self.mul_(factors);
        if product == expr {
            return Ok(expr);
        }
        Ok(match product.node() {
            Node::Add(_) => self.basis_add(fam, &sympy_args(&product))?,
            Node::Mul(_) => self.vnode(fam.mul(), sympy_args(&product)),
            _ => product,
        })
    }
}
