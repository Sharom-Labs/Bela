//! Powers with `AccumulationBounds`: `AccumBounds.__pow__` (also its
//! `_eval_power`) and `__rpow__`.

use super::{bounds, is_accum, is_noo, is_oo, t};
use crate::assume::{Fact, is_number};
use crate::error::{Error, Result};
use crate::expr::{Compound, Context, Expr, Func, Node};

impl Context {
    /// `a ** b` as Python evaluates it.
    pub fn py_pow(&self, a: &Expr, b: &Expr) -> Result<Expr> {
        if is_accum(a) {
            self.accum_pow(a, b)
        } else if is_accum(b) {
            self.accum_rpow(b, a)
        } else {
            Ok(self.pow_(a, b))
        }
    }

    /// `AccumBounds.__pow__(other)`.
    pub fn accum_pow(&self, s: &Expr, other: &Expr) -> Result<Expr> {
        use Compound::{StrictGreaterThan as Gt, StrictLessThan as Lt};
        let (lo, hi) = bounds(s);
        let (one, m_one) = (self.one(), self.int(-1));
        if is_oo(other) {
            return Ok(if t(lo, Fact::ExtendedNonnegative) {
                if self.cmp_truth(Lt, hi, &one)? {
                    self.zero()
                } else if self.cmp_truth(Gt, lo, &one)? {
                    self.oo()
                } else {
                    self.accum_new(&self.zero(), &self.oo())?
                }
            } else if t(hi, Fact::ExtendedNegative) {
                if self.cmp_truth(Gt, lo, &m_one)? {
                    self.zero()
                } else if self.cmp_truth(Lt, hi, &m_one)? {
                    self.zoo()
                } else {
                    self.nan()
                }
            } else if self.cmp_truth(Gt, lo, &m_one)? {
                if self.cmp_truth(Lt, hi, &one)? {
                    self.zero()
                } else {
                    self.accum_new(&self.zero(), &self.oo())?
                }
            } else {
                self.accum_all()
            });
        }
        if is_noo(other) {
            let inv = self.accum_rdiv(s, &one)?;
            return self.py_pow(&inv, &self.oo());
        }
        let pw = |b: &Expr| self.pow_(b, other);
        if t(&self.sub_(hi, lo), Fact::Nonnegative)
            && t(lo, Fact::Nonnegative)
            && t(other, Fact::Nonnegative)
        {
            return self.accum_new(&pw(lo), &pw(hi));
        }
        if t(other, Fact::Zero) {
            return Ok(one);
        }
        if t(other, Fact::Integer) {
            if t(lo, Fact::ExtendedPositive) {
                let (a, b) = (pw(lo), pw(hi));
                return self.accum_new(
                    &self.min_of(vec![a.clone(), b.clone()]),
                    &self.max_of(vec![a, b]),
                );
            }
            if t(hi, Fact::ExtendedNegative) {
                let (a, b) = (pw(hi), pw(lo));
                return self.accum_new(
                    &self.min_of(vec![a.clone(), b.clone()]),
                    &self.max_of(vec![a, b]),
                );
            }
            let rem = self.func_(Func::Mod, vec![other.clone(), self.int(2)]);
            let negative = t(other, Fact::ExtendedNegative);
            if rem.is_zero() {
                if negative {
                    if t(lo, Fact::Zero) {
                        return self.accum_new(&pw(hi), &self.oo());
                    }
                    if t(hi, Fact::Zero) {
                        return self.accum_new(&pw(lo), &self.oo());
                    }
                    let inv = self.accum_rdiv(s, &one)?;
                    return self.py_pow(&inv, &self.neg_(other));
                }
                return self.accum_new(&self.zero(), &self.max_of(vec![pw(lo), pw(hi)]));
            } else if rem.is_one() {
                if negative {
                    if t(lo, Fact::Zero) {
                        return self.accum_new(&pw(hi), &self.oo());
                    }
                    if t(hi, Fact::Zero) {
                        return self.accum_new(&self.neg_oo(), &pw(lo));
                    }
                    let inv = self.accum_rdiv(s, &one)?;
                    return self.py_pow(&inv, &self.neg_(other));
                }
                return self.accum_new(&pw(lo), &pw(hi));
            }
        }
        // a non-integer exponent: 0**neg or neg**frac yields complex
        if (is_number(other) || t(other, Fact::Rational)) && t(lo, Fact::ExtendedNonnegative) {
            let (num, den) = self.as_numer_denom(other);
            if num.is_one() {
                let r = self.div_(&one, &den);
                return self.accum_new(&self.pow_(lo, &r), &self.pow_(hi, &r));
            } else if !den.is_one() {
                let p = self.accum_pow(s, &num)?;
                return self.py_pow(&p, &self.div_(&one, &den));
            }
        }
        if is_accum(other) {
            let (olo, ohi) = bounds(other);
            if t(lo, Fact::ExtendedPositive)
                || (t(lo, Fact::ExtendedNonnegative) && t(olo, Fact::ExtendedNonnegative))
            {
                let p = [self.accum_pow(s, olo)?, self.accum_pow(s, ohi)?];
                if !p.iter().any(|i| matches!(i.node(), Node::Pow(_))) {
                    let a: Vec<Expr> = p
                        .iter()
                        .flat_map(|i| {
                            if i.args().is_empty() {
                                vec![i.clone()]
                            } else {
                                crate::order::sympy_args(i)
                            }
                        })
                        .collect();
                    match (self.seq_min(&a), self.seq_max(&a)) {
                        (Ok(mn), Ok(mx)) => return self.accum_new(&mn, &mx),
                        (Err(Error::Type(_) | Error::RelationalTruth(_)), _)
                        | (_, Err(Error::Type(_) | Error::RelationalTruth(_))) => {}
                        (Err(e), _) | (_, Err(e)) => return Err(e),
                    }
                }
            }
        }
        self.pow_unevaluated(s, other)
    }

    /// `AccumBounds.__rpow__(other)`: `other ** s`.
    pub fn accum_rpow(&self, s: &Expr, other: &Expr) -> Result<Expr> {
        let (lo, hi) = bounds(s);
        if t(other, Fact::Real)
            && t(other, Fact::ExtendedNonnegative)
            && t(&self.sub_(hi, lo), Fact::ExtendedPositive)
        {
            if other.is_one() {
                return Ok(self.one());
            }
            if t(other, Fact::ExtendedPositive) {
                let (mut a, mut b) = (self.pow_(other, lo), self.pow_(other, hi));
                // min(a, b) != a
                if self.cmp_truth(Compound::StrictLessThan, &b, &a)? && b != a {
                    std::mem::swap(&mut a, &mut b);
                }
                return self.accum_new(&a, &b);
            }
            if t(other, Fact::Zero) {
                if t(lo, Fact::Zero) {
                    return self.accum_new(&self.zero(), &self.one());
                }
                if t(lo, Fact::ExtendedPositive) {
                    return Ok(self.zero());
                }
            }
        }
        self.pow_unevaluated(other, s)
    }

    /// Python's `min(a)`: the first item no later item is less than.
    fn seq_min(&self, a: &[Expr]) -> Result<Expr> {
        let mut m = a[0].clone();
        for x in &a[1..] {
            if self.cmp_truth(Compound::StrictLessThan, x, &m)? {
                m = x.clone();
            }
        }
        Ok(m)
    }

    /// Python's `max(a)`.
    fn seq_max(&self, a: &[Expr]) -> Result<Expr> {
        let mut m = a[0].clone();
        for x in &a[1..] {
            if self.cmp_truth(Compound::StrictGreaterThan, x, &m)? {
                m = x.clone();
            }
        }
        Ok(m)
    }
}
