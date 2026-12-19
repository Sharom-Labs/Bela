//! Shor's algorithm (`shor.py`): the continued-fraction helpers and the
//! classical part of `shor`; the controlled mod gate `CMod` is
//! unfinished upstream, so period finding raises as SymPy's does.
#[allow(unused_imports)]
use crate::prelude::*;

use crate::error::Error;
use crate::{Expr, Result};

const CMOD_UNFINISHED: &str = "The CMod gate has not been completed.";

/// The terms of the continued fraction of `p/q` (`q > 0`).
fn continued_fraction(mut p: i64, mut q: i64) -> Vec<i64> {
    let mut terms = vec![];
    while q != 0 {
        let a = p.div_euclid(q);
        terms.push(a);
        (p, q) = (q, p - a * q);
    }
    terms
}

/// `ratioize(list, N)`.
fn ratioize(list: &[i64], n: i64) -> i64 {
    if list[0] > n {
        return 0;
    }
    if list.len() == 1 {
        return list[0];
    }
    list[0] + ratioize(&list[1..], n)
}

fn gcd(a: i64, b: i64) -> i64 {
    let (mut a, mut b) = (a.abs(), b.abs());
    while b != 0 {
        (a, b) = (b, a % b);
    }
    a
}

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub trait QuantumGateShorContext {
    /// `getr(x, y, N)`.
    fn shor_getr(&self, x: i64, y: i64, n: i64) -> Result<Expr>;
    /// `ratioize(list, N)`.
    fn shor_ratioize(&self, list: &[i64], n: i64) -> Result<Expr>;
    /// `shor(N)` with the random base `a`: a common factor, else the period
    /// finding (which needs the unfinished `CMod` gate).
    fn shor(&self, n: i64, a: i64) -> Result<Expr>;
    /// `period_find(a, N)`.
    fn shor_period_find(&self, _a: i64, _n: i64) -> Result<Expr>;
}

impl QuantumGateShorContext for crate::Context {
    fn shor_getr(&self, x: i64, y: i64, n: i64) -> Result<Expr> {
        if y == 0 {
            return Err(Error::ZeroDivision("The denominator cannot be 0.".into()));
        }
        let (x, y) = if y < 0 { (-x, -y) } else { (x, y) };
        Ok(self.integer(ratioize(&continued_fraction(x, y), n)))
    }
    fn shor_ratioize(&self, list: &[i64], n: i64) -> Result<Expr> {
        if list.is_empty() {
            return Err(Error::Index("list index out of range".into()));
        }
        Ok(self.integer(ratioize(list, n)))
    }
    fn shor(&self, n: i64, a: i64) -> Result<Expr> {
        let g = gcd(n, a);
        if g != 1 {
            return Ok(self.integer(g));
        }
        self.shor_period_find(a, n)
    }
    fn shor_period_find(&self, _a: i64, _n: i64) -> Result<Expr> {
        Err(Error::NotImplemented(CMOD_UNFINISHED.into()))
    }
}
