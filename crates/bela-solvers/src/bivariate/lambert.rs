//! `_lambert(eq, x)` of `sympy/solvers/bivariate.py`: the solutions of
//! `a*log(b*X + c) + d*X + f = 0` in terms of `LambertW`.
//!
//! Ported from SymPy 1.14, Copyright (c) SymPy Development Team,
//! BSD-3-Clause.
use crate::prelude::SolveContext;
#[allow(unused_imports)]
use crate::prelude::*;
use bela_polytools::prelude::RootsResultsContext as _;
#[allow(unused_imports)]
use bela_polytools::prelude::*;
#[allow(unused_imports)]
use bela_sets::prelude::*;

use super::FuncKind;
use crate::error::Result;
use crate::expr::{Expr, Func};
use crate::solve::{SolveFlags, SolveOutput};
use crate::util::is_func;

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub(crate) trait BivariateLambertContextInternal {
    /// `_lambert(eq, x)`: `[]` when the assumptions are violated.
    fn lambert(&self, eq: &Expr, x: &Expr) -> Result<Vec<Expr>>;
}

impl BivariateLambertContextInternal for crate::Context {
    fn lambert(&self, eq: &Expr, x: &Expr) -> Result<Vec<Expr>> {
        let eq0 = self.mexpand_rec(&self.expand_log_full(eq, true, false, false)?);
        let Some(mut mainlog) = self.mostfunc(&eq0, FuncKind::Log, Some(x)) else {
            return Ok(vec![]);
        };
        let mut eq = eq0;
        let mut other = self.subs(&eq, &mainlog, &self.zero())?;
        let nother = self.neg(&other)?;
        if is_func(&nother, Func::Log) {
            eq = self.subs(&self.sub(&eq, &other)?, &mainlog, &mainlog.args()[0])?;
            mainlog = mainlog.args()[0].clone();
            if !is_func(&mainlog, Func::Log) {
                return Ok(vec![]);
            }
            other = self.neg(&nother.args()[0])?;
            eq = self.add([eq, other.clone()])?;
        }
        if !self.free_symbols(&other).contains(x) {
            return Ok(vec![]);
        }
        let (d, f, x2) = self.linab(&other, x)?;
        let logterm = match self.collect(
            &self.sub(&eq, &other)?,
            std::slice::from_ref(&mainlog),
            true,
            None,
        )? {
            Ok(e) => e,
            Err(_) => return Ok(vec![]),
        };
        let a = match self.as_coefficient_of(&logterm, &mainlog) {
            Some(a) if !self.free_symbols(&a).contains(x) => a,
            _ => return Ok(vec![]),
        };
        let (b, c, x1) = self.linab(&mainlog.args()[0], x)?;
        if x1 != x2 {
            return Ok(vec![]);
        }
        // invert the generator X1 so we have x(u)
        let u = self.dummy(Some("rhs"), &[], None)?;
        let xusolns = match self.solve(
            vec![self.sub(&x1, &u)?],
            true,
            vec![x.clone()],
            false,
            SolveFlags::default(),
        )? {
            SolveOutput::Exprs(v) => v,
            _ => return Ok(vec![]),
        };
        // sol = -c/b + (a/d)*LambertW(arg, k) for the branches k = -1
        // (when real) and 0, with arg = d/(a*b)*exp((c*d - b*f)/a/b)
        // taken through the p-th roots of exp(A/p) = exp(A)**(1/p).
        let ab = self.mul([a.clone(), b.clone()])?;
        let q = self.div(
            &self.sub(
                &self.mul([c.clone(), d.clone()])?,
                &self.mul([b.clone(), f])?,
            )?,
            &ab,
        )?;
        let (num, den) = self.as_numer_denom(&q);
        let (p, den) = self.as_coeff_mul(&den);
        let p = p.expr(self);
        let e = self.func(Func::Exp, &[self.div(&num, &den)?])?;
        let t = self.dummy(Some("t"), &[], None)?;
        let tp = self.sub(&self.pow(&t, &p)?, &e)?;
        let roots = match self.roots_expr(&tp, std::slice::from_ref(&t), Default::default())? {
            Some(raw) => self.roots_merge(raw),
            None => vec![],
        };
        let dab = self.div(&d, &ab)?;
        let rhs0 = self.neg(&self.div(&c, &b)?)?;
        let ad = self.div(&a, &d)?;
        let mut sol = vec![];
        for (root, _) in roots {
            let arg = self.mul([dab.clone(), root])?;
            for k in [-1, 0] {
                let w = self.func(Func::LambertW, &[arg.clone(), self.integer(k)])?;
                if k != 0 && crate::assume::facts(&w).real() != Some(true) {
                    continue;
                }
                let rhs = self.add([rhs0.clone(), self.mul([ad.clone(), w])?])?;
                for xu in &xusolns {
                    sol.push(self.subs(xu, &u, &rhs)?);
                }
            }
        }
        Ok(sol)
    }
}
