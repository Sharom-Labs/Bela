//! The scalings `x -> k**a*x`, `y -> k**b*y` that leave an equation as it is.
#[allow(unused_imports)]
use crate::prelude::*;

use super::Jet;
use crate::Result;
use crate::expr::{Context, Expr, Node};
use crate::ode::util::*;

/// What stays the same under a scaling.
pub(in crate::ode) enum Scaling {
    /// `y -> k*y`: the equation is homogeneous in `y` and its derivatives.
    Function,
    /// `x -> k*x`, `y -> k**n*y`.
    Both(Expr),
}

/// The power of `k` in the scaled expression is `a*weight.0 + b*weight.1`.
type Weight = (Expr, Expr);

struct Weights<'a> {
    c: &'a Context,
    jet: &'a Jet,
    /// Each has to be zero: `a*w.0 + b*w.1`.
    zero: Vec<Weight>,
}

impl Weights<'_> {
    fn gap(&self, a: &Weight, b: &Weight) -> Weight {
        (sub(self.c, &a.0, &b.0), sub(self.c, &a.1, &b.1))
    }

    fn of(&mut self, e: &Expr) -> Weight {
        let c = self.c;
        let j = self.jet;
        let one = |a: i64, b: i64| (int(c, a), int(c, b));
        for (s, a, b) in [(&j.x, 1, 0), (&j.y, 0, 1), (&j.p, -1, 1), (&j.q, -2, 1)] {
            if e == s {
                return one(a, b);
            }
        }
        if !j.variables().iter().any(|s| has(e, s)) {
            return one(0, 0);
        }
        match e.node() {
            Node::Mul(factors) => {
                let (mut a, mut b) = (vec![], vec![]);
                for f in factors.iter() {
                    let w = self.of(f);
                    a.push(w.0);
                    b.push(w.1);
                }
                (add(c, a), add(c, b))
            }
            Node::Add(terms) => {
                let first = self.of(&terms[0]);
                for t in terms.iter().skip(1) {
                    let other = self.of(t);
                    let gap = self.gap(&other, &first);
                    self.zero.push(gap);
                }
                first
            }
            Node::Pow([base, exponent]) => {
                let inside = self.of(exponent);
                self.zero.push(inside);
                let w = self.of(base);
                if j.variables().iter().any(|s| has(exponent, s)) {
                    self.zero.push(w);
                    return one(0, 0);
                }
                (m2(c, &w.0, exponent), m2(c, &w.1, exponent))
            }
            _ => {
                for a in e.args() {
                    let w = self.of(a);
                    self.zero.push(w);
                }
                one(0, 0)
            }
        }
    }
}

/// The scalings of an equation without a sum in a denominator.
pub(in crate::ode) fn scalings(c: &Context, jet: &Jet) -> Result<Vec<Scaling>> {
    let mut w = Weights {
        c,
        jet,
        zero: vec![],
    };
    w.of(&jet.e);
    let mut conditions = vec![];
    for (a, b) in &w.zero {
        let (a, b) = (expand(c, a)?, expand(c, b)?);
        if !a.is_zero() || !b.is_zero() {
            conditions.push((a, b));
        }
    }
    let Some((a, b)) = conditions.first().cloned() else {
        return Ok(vec![Scaling::Function, Scaling::Both(c.zero())]);
    };
    for (d, e) in &conditions[1..] {
        if !expand(c, &sub(c, &m2(c, &a, e), &m2(c, &b, d)))?.is_zero() {
            return Ok(vec![]);
        }
    }
    Ok(vec![if a.is_zero() {
        Scaling::Both(c.zero())
    } else if b.is_zero() {
        Scaling::Function
    } else {
        Scaling::Both(cancel(c, &neg(c, &div(c, &a, &b)))?)
    }])
}
