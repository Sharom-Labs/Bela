//! Matrix-valued probability expressions (`symbolic_multivariate_probability.py`).
//!
//! Ported from SymPy 1.14, Copyright (c) SymPy Development Team, BSD-3-Clause.
#[allow(unused_imports)]
use crate::prelude::*;

use super::{StatsClass as C, class_of, is_random, is_random_symbol};
use crate::error::{Error, Result};
use crate::expr::{Expr, Node};
use bela_matrices::expressions::MatClass;
use bela_matrices::expressions::shape;
use bela_matrices::expressions::{self as me};

fn is_add(e: &Expr) -> bool {
    matches!(e.node(), Node::Add(_)) || me::is(e, MatClass::MatAdd)
}

fn is_mul(e: &Expr) -> bool {
    matches!(e.node(), Node::Mul(_)) || me::is(e, MatClass::MatMul)
}

fn args(e: &Expr) -> Vec<Expr> {
    if matches!(e.node(), Node::Add(_) | Node::Mul(_)) {
        crate::order::sympy_args(e)
    } else {
        e.args().to_vec()
    }
}

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub trait MatrixSymbolicContext {
    /// Native shape and vector validation for the matrix probability classes.
    fn stats_matrix_shape(&self, e: &Expr) -> Result<(Expr, Expr)>;
}

impl MatrixSymbolicContext for crate::Context {
    fn stats_matrix_shape(&self, e: &Expr) -> Result<(Expr, Expr)> {
        let a = e.args();
        match class_of(e) {
            Some(C::RandomMatrixSymbol) => Ok((a[1].clone(), a[2].clone())),
            Some(C::ExpectationMatrix) => shape(&a[0]),
            Some(C::VarianceMatrix) => {
                let (r, c) = shape(&a[0])?;
                if !r.is_one() && !c.is_one() {
                    return Err(Error::Shape("Expression is not a vector".into()));
                }
                let n = if c.is_one() { r } else { c };
                Ok((n.clone(), n))
            }
            Some(C::CrossCovarianceMatrix) => {
                let (r1, c1) = shape(&a[0])?;
                let (r2, c2) = shape(&a[1])?;
                if (!r1.is_one() && !c1.is_one()) || (!r2.is_one() && !c2.is_one()) || c1 != c2 {
                    return Err(Error::Shape("Expression is not a vector".into()));
                }
                if c1.is_one() && c2.is_one() {
                    Ok((r1, r2))
                } else {
                    Ok((self.one(), self.one()))
                }
            }
            _ => Err(Error::Attribute(
                "not a matrix probability expression".into(),
            )),
        }
    }
}

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub(crate) trait MatrixSymbolicContextInternal {
    /// `expand` of the matrix probability classes, preserving matrix order.
    fn stats_matrix_expand(&self, e: &Expr) -> Result<Expr>;
    fn matrix_expectation_expand(&self, e: &Expr) -> Result<Expr>;
    fn matrix_variance_expand(&self, e: &Expr) -> Result<Expr>;
    fn matrix_covariance_expand(&self, e: &Expr) -> Result<Expr>;
    /// CrossCovarianceMatrix._expand_single_argument, including its ordered
    /// products (not the scalar covariance routine's sorted random factors).
    fn matrix_covariance_terms(&self, e: &Expr) -> Result<Vec<(Expr, Expr)>>;
}

impl MatrixSymbolicContextInternal for crate::Context {
    fn stats_matrix_expand(&self, e: &Expr) -> Result<Expr> {
        match class_of(e) {
            Some(C::ExpectationMatrix) => self.matrix_expectation_expand(e),
            Some(C::VarianceMatrix) => self.matrix_variance_expand(e),
            Some(C::CrossCovarianceMatrix) => self.matrix_covariance_expand(e),
            _ => Ok(e.clone()),
        }
    }
    fn matrix_expectation_expand(&self, e: &Expr) -> Result<Expr> {
        let expr = &e.args()[0];
        let condition = e.args().get(1);
        if !is_random(expr) {
            return Ok(expr.clone());
        }
        let expand_terms = |x: &Expr| -> Result<Expr> {
            let terms = args(x)
                .iter()
                .map(|a| self.stats_expand(&self.expectation_node(a, condition)?))
                .collect::<Result<Vec<_>>>()?;
            self.add(terms)
        };
        if is_add(expr) {
            return expand_terms(expr);
        }
        let expanded = me::expand::expand(expr, false)?;
        if is_add(&expanded) {
            return expand_terms(&expanded);
        }
        if is_mul(expr) {
            let (mut rv, mut nonrv, mut postnon) = (vec![], vec![], vec![]);
            for a in args(expr) {
                if is_random(&a) {
                    if rv.is_empty() {
                        nonrv.append(&mut postnon);
                    } else {
                        rv.append(&mut postnon);
                    }
                    rv.push(a);
                } else if me::is_matrix(&a) {
                    postnon.push(a);
                } else {
                    nonrv.push(a);
                }
            }
            if nonrv.is_empty() {
                return Ok(e.clone());
            }
            let inner = self.expectation_node(&self.mul(rv)?, condition)?;
            return self.mul([self.mul(nonrv)?, inner, self.mul(postnon)?]);
        }
        Ok(e.clone())
    }
    fn matrix_variance_expand(&self, e: &Expr) -> Result<Expr> {
        let arg = &e.args()[0];
        let condition = e.args().get(1);
        if !is_random(arg) {
            let (r, c) = self.stats_matrix_shape(e)?;
            return me::special::zero(self, &r, &c);
        }
        if is_random_symbol(arg) {
            return Ok(e.clone());
        }
        if is_add(arg) {
            let rv: Vec<Expr> = args(arg).into_iter().filter(is_random).collect();
            let mut terms = vec![];
            for (i, a) in rv.iter().enumerate() {
                terms.push(self.stats_expand(&self.variance_node(a, condition)?)?);
                for b in &rv[i + 1..] {
                    let cv = self.stats_expand(&self.covariance_node(a, b, condition)?)?;
                    terms.push(self.mul([self.int(2), cv])?);
                }
            }
            return self.add(terms);
        }
        if is_mul(arg) {
            let (rv, nonrv): (Vec<_>, Vec<_>) = args(arg).into_iter().partition(is_random);
            if rv.is_empty() {
                let (r, c) = self.stats_matrix_shape(e)?;
                return me::special::zero(self, &r, &c);
            }
            if nonrv.is_empty() || rv.len() > 1 {
                return Ok(e.clone());
            }
            let coefficient = self.mul(nonrv)?;
            let inner = self.variance_node(&self.mul(rv)?, condition)?;
            return self.mul([
                coefficient.clone(),
                inner,
                me::doit::transpose(&coefficient)?,
            ]);
        }
        Ok(e.clone())
    }
    fn matrix_covariance_expand(&self, e: &Expr) -> Result<Expr> {
        let (a, b) = (&e.args()[0], &e.args()[1]);
        let condition = e.args().get(2);
        if a == b {
            return self.stats_expand(&self.variance_node(a, condition)?);
        }
        if !is_random(a) || !is_random(b) {
            let (r, c) = self.stats_matrix_shape(e)?;
            return me::special::zero(self, &r, &c);
        }
        if is_random_symbol(a) && is_random_symbol(b) {
            return Ok(e.clone());
        }
        let l1 = self.matrix_covariance_terms(&me::expand::expand(a, false)?)?;
        let l2 = self.matrix_covariance_terms(&me::expand::expand(b, false)?)?;
        let mut terms = vec![];
        for (ca, ra) in &l1 {
            for (cb, rb) in &l2 {
                let cv = self.covariance_node(ra, rb, condition)?;
                terms.push(self.mul([ca.clone(), cv, me::doit::transpose(cb)?])?);
            }
        }
        self.add(terms)
    }
    fn matrix_covariance_terms(&self, e: &Expr) -> Result<Vec<(Expr, Expr)>> {
        let pair = |x: &Expr| -> Result<(Expr, Expr)> {
            let (rv, nonrv): (Vec<_>, Vec<_>) = args(x).into_iter().partition(is_random);
            Ok((self.mul(nonrv)?, self.mul(rv)?))
        };
        if is_random_symbol(e) {
            return Ok(vec![(self.one(), e.clone())]);
        }
        if is_add(e) {
            let mut out = vec![];
            for a in args(e) {
                if is_mul(&a) {
                    out.push(pair(&a)?);
                } else if is_random(&a) {
                    out.push((self.one(), a));
                }
            }
            return Ok(out);
        }
        if is_mul(e) {
            return Ok(vec![pair(e)?]);
        }
        Ok(vec![(self.one(), e.clone())])
    }
}
