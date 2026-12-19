//! `VectorAdd(*args)` and `DyadicAdd(*args)` (`BasisDependentAdd.__new__`),
//! and what `Add(*args)` does with vectors (SymPy's constructor
//! postprocessor for `Vector`).
#[allow(unused_imports)]
use crate::prelude::*;

use super::super::{Family, family, is_vector, is_vector_kind, is_zero_of, type_error};
use crate::error::Result;
use crate::expr::{Expr, Node};
use crate::order::{compare, sympy_args};

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub trait BasisAddContext {
    /// `VectorAdd(*args)` (or `DyadicAdd`): the terms combined by base,
    /// the zero for none and the term itself for one.
    fn basis_add(&self, fam: Family, args: &[Expr]) -> Result<Expr>;
}

impl BasisAddContext for crate::Context {
    fn basis_add(&self, fam: Family, args: &[Expr]) -> Result<Expr> {
        let mut bases: Vec<Expr> = Vec::new();
        let mut measures: Vec<Expr> = Vec::new();
        for arg in args {
            let arg = if family(arg) == Some(fam) {
                arg.clone()
            } else {
                match arg.node() {
                    Node::Mul(_) => self.basis_mul(fam, &sympy_args(arg))?,
                    Node::Add(_) => self.basis_add(fam, &sympy_args(arg))?,
                    _ => return Err(type_error(format!("{arg} cannot be interpreted correctly"))),
                }
            };
            if is_zero_of(&arg) && family(&arg) == Some(fam) {
                continue;
            }
            for (base, m) in self.components(&arg)? {
                match bases.iter().position(|b| *b == base) {
                    Some(i) => measures[i] = self.add_(vec![measures[i].clone(), m]),
                    None => {
                        bases.push(base);
                        measures.push(m);
                    }
                }
            }
        }
        let mut terms = Vec::with_capacity(bases.len());
        for (base, m) in bases.iter().zip(&measures) {
            if !m.is_zero() {
                terms.push(self.basis_mul(fam, &[base.clone(), m.clone()])?);
            }
        }
        Ok(match terms.len() {
            0 => self.basis_zero(fam),
            1 => terms.pop().unwrap(),
            _ => {
                terms.sort_by(compare);
                self.vnode(fam.add(), terms)
            }
        })
    }
}

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub(crate) trait BasisAddContextInternal {
    /// `Add(*args)` of terms among which there is a vector: the sum of the
    /// terms that are vectors, `VectorAdd(*vectors).doit(deep=False)`.
    fn vector_add_post(&self, sum: Expr) -> Expr;
}

impl BasisAddContextInternal for crate::Context {
    fn vector_add_post(&self, sum: Expr) -> Expr {
        let Node::Add(terms) = sum.node() else {
            return sum;
        };
        if !terms.iter().any(is_vector) {
            return sum;
        }
        let vectors: Vec<Expr> = sympy_args(&sum)
            .into_iter()
            .filter(is_vector_kind)
            .collect();
        match self
            .basis_add(Family::Vector, &vectors)
            .and_then(|v| self.vector_doit_shallow(&v))
        {
            Ok(v) => v,
            Err(e) => {
                crate::build::defer_error(e);
                sum
            }
        }
    }
}
