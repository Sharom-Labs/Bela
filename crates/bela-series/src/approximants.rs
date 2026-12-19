//! `approximants`: the Padé approximants of a series from its
//! coefficients, by continued fractions (`sympy/series/approximants.py`).
//!
//! Ported from SymPy 1.14, Copyright (c) SymPy Development Team,
//! BSD-3-Clause.
#[allow(unused_imports)]
use crate::prelude::*;
#[allow(unused_imports)]
use bela_polytools::prelude::*;

use crate::error::Result;
use crate::expr::{Context, Expr};

/// The approximants of `approximants(l, X, simplify)`, one per
/// [`Approximants::next_term`] (SymPy's generator).
pub struct Approximants {
    ctx: Context,
    l: Vec<Expr>,
    x: Expr,
    simplify: bool,
    p1: Vec<Expr>,
    q1: Vec<Expr>,
    p2: Vec<Expr>,
    q2: Vec<Expr>,
    done: bool,
}

impl Approximants {
    /// The next approximant, or `None` when there are no more.
    pub fn next_term(&mut self) -> Result<Option<Expr>> {
        if self.done || self.l.is_empty() {
            self.done = true;
            return Ok(None);
        }
        let c = &self.ctx;
        let l = &self.l;
        let mut b = 0;
        while l[b].is_zero() {
            b += 1;
            if b == l.len() {
                self.done = true;
                return Ok(None);
            }
        }
        let mut m = vec![c.div_(&c.one(), &l[b])];
        for k in b + 1..l.len() {
            let mut s = c.zero();
            for j in b..k {
                // SymPy indexes m[b - j - 1], from the end of the list.
                let idx = m.len() + b - j - 1;
                s = c.sub_(&s, &c.mul_(vec![l[j + 1].clone(), m[idx].clone()]));
            }
            m.push(c.div_(&s, &l[b]));
        }
        let a = std::mem::replace(&mut m[0], c.zero());
        self.l = m;
        let combine = |lo: &[Expr], hi: &[Expr]| {
            let mut v = vec![c.zero(); hi.len().max(b + lo.len())];
            for (k, h) in hi.iter().enumerate() {
                v[k] = c.mul_(vec![a.clone(), h.clone()]);
            }
            for k in b..b + lo.len() {
                v[k] = c.add_(vec![v[k].clone(), lo[k - b].clone()]);
            }
            while v.last().is_some_and(Expr::is_zero) {
                v.pop();
            }
            v
        };
        let p = combine(&self.p1, &self.p2);
        let q = combine(&self.q1, &self.q2);
        self.p1 = std::mem::replace(&mut self.p2, p.clone());
        self.q1 = std::mem::replace(&mut self.q2, q.clone());
        let mut lcm = c.one();
        for e in p.iter().chain(&q) {
            let (_, d) = c.fraction(e, false);
            lcm = c.poly_lcm(&lcm, &d, &[])?;
        }
        let poly = |v: &[Expr]| {
            let terms = v.iter().enumerate().map(|(k, e)| {
                let xk = c.pow_(&self.x, &c.int(k as i64));
                c.mul_(vec![lcm.clone(), e.clone(), xk])
            });
            c.add_(terms.collect())
        };
        let out = c.div_(&poly(&p), &poly(&q));
        if self.simplify {
            return c.simplify(&out, Default::default()).map(Some);
        }
        Ok(Some(out))
    }
}

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub trait ApproximantsContext {
    /// `approximants(l, X, simplify)`.
    fn approximants(&self, l: Vec<Expr>, x: &Expr, simplify: bool) -> Approximants;
}

impl ApproximantsContext for crate::Context {
    fn approximants(&self, l: Vec<Expr>, x: &Expr, simplify: bool) -> Approximants {
        Approximants {
            ctx: self.clone(),
            l,
            x: x.clone(),
            simplify,
            p1: vec![self.one()],
            q1: vec![self.zero()],
            p2: vec![self.zero()],
            q2: vec![self.one()],
            done: false,
        }
    }
}
