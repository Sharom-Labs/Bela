//! `_primal_dual(M, factor)`: the primal and dual problems of the matrix
//! `[[A, b], [c, d]]` as objectives and relational constraints in the
//! symbols `x1, x2, ...` and `y1, y2, ...`.
#[allow(unused_imports)]
use crate::prelude::*;

use super::Mat;
use crate::error::Result;
use crate::expr::{Compound, Expr, Func, Node, Special};

/// `((F, primal constraints), (f, dual constraints))`.
pub type PrimalDual = ((Expr, Vec<Expr>), (Expr, Vec<Expr>));

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub trait SimplexPrimalDualContext {
    /// `_primal_dual(M, factor)` for `M = [[A, b], [c, d]]`.
    fn primal_dual(
        &self,
        a: &Mat,
        b: &[Expr],
        c: &[Expr],
        d: &Expr,
        factor: bool,
    ) -> Result<PrimalDual>;
}

impl SimplexPrimalDualContext for crate::Context {
    fn primal_dual(
        &self,
        a: &Mat,
        b: &[Expr],
        c: &[Expr],
        d: &Expr,
        factor: bool,
    ) -> Result<PrimalDual> {
        let (m, n) = (b.len(), c.len());
        let x: Vec<Expr> = (1..=n).map(|i| self.symbol(&format!("x{i}"))).collect();
        let y: Vec<Expr> = (1..=m).map(|i| self.symbol(&format!("y{i}"))).collect();
        let dot = |u: &[Expr], v: &[Expr]| -> Result<Expr> {
            self.add(
                u.iter()
                    .zip(v)
                    .map(|(p, q)| self.mul([p.clone(), q.clone()]))
                    .collect::<Result<Vec<_>>>()?,
            )
        };
        let big_f = self.sub(&dot(c, &x)?, d)?;
        let small_f = self.sub(&dot(&y, b)?, d)?;
        let ax: Vec<Expr> = a.iter().map(|row| dot(row, &x)).collect::<Result<_>>()?;
        let ya: Vec<Expr> = (0..n)
            .map(|j| {
                let col: Vec<Expr> = a.iter().map(|row| row[j].clone()).collect();
                dot(&y, &col)
            })
            .collect::<Result<_>>()?;
        Ok((
            (big_f, self.pd_ineq(&ax, b, Compound::GreaterThan, factor)?),
            (small_f, self.pd_ineq(&ya, c, Compound::LessThan, factor)?),
        ))
    }
}

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub(crate) trait SimplexPrimalDualContextInternal {
    /// `ineq(L, r, op)` of `_primal_dual`.
    fn pd_ineq(&self, l: &[Expr], r: &[Expr], op: Compound, factor: bool) -> Result<Vec<Expr>>;
}

impl SimplexPrimalDualContextInternal for crate::Context {
    fn pd_ineq(&self, l: &[Expr], r: &[Expr], op: Compound, factor: bool) -> Result<Vec<Expr>> {
        let mut rv = vec![];
        for (i, j) in l.iter().zip(r) {
            let mut rel = self.relational(op, i, j)?;
            match rel.node() {
                Node::Special(Special::True) => continue,
                Node::Special(Special::False) => return Ok(vec![rel]),
                _ => {}
            }
            if factor && let Node::Compound(k, a) = rel.node() {
                let k = *k;
                let lhs = self.factor_terms(&a[0], false, false, true);
                let rhs = self.factor_terms(&a[1], false, false, true);
                if let Node::Mul(_) = lhs.node() {
                    let args = crate::order::sympy_args(&lhs);
                    let m = self.func(Func::Mod, &[rhs.clone(), args[0].clone()])?;
                    if m.is_zero() {
                        let s = self.func(Func::Sign, std::slice::from_ref(&args[0]))?;
                        let ab = self.func(Func::Abs, std::slice::from_ref(&args[0]))?;
                        let q = self.func(Func::Floor, &[self.div(&rhs, &ab)?])?;
                        rel = self.relational(k, &self.mul([s, args[1].clone()])?, &q)?;
                    }
                }
            }
            rv.push(rel);
        }
        Ok(rv)
    }
}
