//! The multivariate gamma function `multigamma(x, p)`
//! (`sympy/functions/special/gamma_functions.py`), which evaluates to a
//! product of gamma functions.
//!
//! Ported from SymPy 1.14, Copyright (c) SymPy Development Team,
//! BSD-3-Clause.
#[allow(unused_imports)]
use crate::prelude::*;

use crate::assume::facts;
use crate::error::{Error, Result};
use crate::expr::{Compound, Expr, Func, Node, Special};
use crate::number::Number;

/// `intlike(n)`: a number with an integer value.
fn intlike(n: &Expr) -> bool {
    match n.as_number() {
        Some(Number::Integer(_)) => true,
        Some(Number::Float(f)) => f.is_integer_valued(),
        _ => false,
    }
}

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub trait MultigammaContextInternal {
    /// `multigamma.eval(x, p)`:
    /// `(pi**(p*(p - 1)/4)*Product(gamma(x + (1 - k)/2), (k, 1, p))).doit()`.
    fn eval_multigamma(&self, x: &Expr, p: &Expr) -> Result<Option<Expr>>;
    /// `multigamma.fdiff(2)` (SymPy's derivative in the order `p` is that
    /// in `x`): `self*Sum(polygamma(0, x + (1 - k)/2), (k, 1, p))`.
    fn multigamma_fdiff(&self, e: &Expr, a: &[Expr], i: usize) -> Option<Expr>;
    /// `multigamma._eval_is_real`.
    fn multigamma_is_real(&self, x: &Expr, p: &Expr) -> Result<Option<bool>>;
}

impl MultigammaContextInternal for crate::Context {
    fn eval_multigamma(&self, x: &Expr, p: &Expr) -> Result<Option<Expr>> {
        let fp = facts(p);
        if fp.positive() == Some(false) || fp.integer() == Some(false) {
            return Err(Error::InvalidArgument(
                "Order parameter p must be positive integer.".into(),
            ));
        }
        let one = self.one();
        let k = self.dummy(Some("k"), &[], None)?;
        let g = self.sf1(
            Func::Gamma,
            &self.a2(x, &self.div_(&self.sub_(&one, &k), &self.int(2))),
        );
        let lim = self.tuple_(vec![k, one.clone(), p.clone()]);
        let prod = self.limits_new_(Compound::Product, &g, vec![lim], 1)?;
        let e = self.div_(&self.m2(p, &self.sub_(p, &one)), &self.int(4));
        let r = self.m2(&self.pow_(&self.special(Special::Pi), &e), &prod);
        self.doit(&r).map(Some)
    }
    fn multigamma_fdiff(&self, e: &Expr, a: &[Expr], i: usize) -> Option<Expr> {
        if i != 1 {
            return None;
        }
        let (x, p) = (&a[0], &a[1]);
        let one = self.one();
        let k = self.dummy(Some("k"), &[], None).ok()?;
        let t = self.a2(x, &self.div_(&self.sub_(&one, &k), &self.int(2)));
        let pg = self.sf2(Func::Polygamma, &self.zero(), &t);
        let lim = self.tuple_(vec![k, one, p.clone()]);
        let s = self.limits_new_(Compound::Sum, &pg, vec![lim], 1).ok()?;
        Some(self.m2(e, &s))
    }
    fn multigamma_is_real(&self, x: &Expr, p: &Expr) -> Result<Option<bool>> {
        let y = self.m2(&self.int(2), x);
        let p1 = self.sub_(p, &self.one());
        let le = self.relational(Compound::LessThan, &y, &p1)?;
        let truth = |r: &Expr| -> Result<bool> {
            match r.node() {
                Node::Special(Special::True) => Ok(true),
                Node::Special(Special::False) => Ok(false),
                _ => Err(Error::Type(format!(
                    "cannot determine truth value of Relational: {}",
                    crate::display::to_str(r)
                ))),
            }
        };
        let fy = facts(&y);
        if fy.integer() == Some(true) && matches!(le.node(), Node::Special(Special::True)) {
            return Ok(Some(false));
        }
        if intlike(&y) && truth(&le)? {
            return Ok(Some(false));
        }
        let gt = self.relational(Compound::StrictGreaterThan, &y, &p1)?;
        if truth(&gt)? || fy.noninteger() == Some(true) {
            return Ok(Some(true));
        }
        Ok(None)
    }
}
