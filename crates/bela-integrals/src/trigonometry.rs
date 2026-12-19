//! `trigintegrate` (`sympy/integrals/trigonometry.py`): integrals of
//! `sin(a*x)**n*cos(a*x)**m` for integers `n` and `m`.
//!
//! Ported from SymPy 1.14, Copyright (c) SymPy Development Team,
//! BSD-3-Clause.
#[allow(unused_imports)]
use crate::prelude::*;

use std::sync::Arc;

use crate::error::Result;
use crate::expr::{Compound, Context, Expr, Func, Special, WildProperty};
use crate::number::Number;

use super::Conds;
use super::integral::EvalKw;

/// The Wild property `isinstance(n, Integer)`.
#[derive(Debug)]
struct IsInteger;

impl WildProperty for IsInteger {
    fn id(&self) -> u64 {
        0x7419_1e6e_0000_0001
    }

    fn test(&self, e: &Expr) -> bool {
        matches!(e.as_number(), Some(Number::Integer(_)))
    }

    fn as_any(&self) -> &dyn std::any::Any {
        self
    }
}

fn int_of(e: &Expr) -> i64 {
    match e.as_number() {
        Some(Number::Integer(i)) => i.to_i64().unwrap_or(0),
        _ => 0,
    }
}

fn ax_of(c: &Context, a: &Expr, x: &Expr) -> Expr {
    c.mul_(vec![a.clone(), x.clone()])
}

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub trait TrigonometryContext {
    /// `trigintegrate(f, x, conds)`, or None when `f` isn't of the form.
    fn trigintegrate(&self, f: &Expr, x: &Expr, conds: Conds) -> Result<Option<Expr>>;
}

impl TrigonometryContext for crate::Context {
    fn trigintegrate(&self, f: &Expr, x: &Expr, conds: Conds) -> Result<Option<Expr>> {
        let xs = vec![x.clone()];
        let a = self.wild("a", &[], xs.clone(), vec![])?;
        let prop: Arc<dyn WildProperty> = Arc::new(IsInteger);
        let n = self.wild("n", &[], xs.clone(), vec![prop.clone()])?;
        let m = self.wild("m", &[], xs, vec![prop])?;
        let ax = self.mul_(vec![a.clone(), x.clone()]);
        let pat = self.mul_(vec![
            self.pow_(&self.sin_(&ax), &n),
            self.pow_(&self.cos_(&ax), &m),
        ]);
        let f = self.rewrite(f, crate::rewrite::Target::Sincos)?;
        let Some(mm) = self.pattern_match(&f, &pat, false)? else {
            return Ok(None);
        };
        let get = |w: &Expr| {
            mm.0.iter()
                .find(|(k, _)| k == w)
                .map(|(_, v)| v.clone())
                .unwrap_or_else(|| self.zero())
        };
        let (ne, me) = (get(&n), get(&m));
        let (n, m) = (int_of(&ne), int_of(&me));
        if n == 0 && m == 0 {
            return Ok(Some(x.clone()));
        }
        let zz = if n == 0 { x.clone() } else { self.zero() };
        let a = get(&a);
        let tru = self.special(Special::True);
        let piecewise = |e: Expr| -> Result<Expr> {
            if conds == Conds::Piecewise {
                let ne = self.relational(Compound::Unequality, &a, &self.zero())?;
                Ok(self.piecewise(vec![(e, ne), (zz.clone(), tru.clone())], true))
            } else {
                Ok(e)
            }
        };
        let odd = |k: i64| k % 2 != 0;
        if odd(n) || odd(m) {
            let u = self.dummy(Some("u"), &[], None)?;
            let (mut n_, mut m_) = (odd(n), odd(m));
            if n_ && m_ {
                if n < 0 && m > 0 {
                    (n_, m_) = (false, true);
                } else if m < 0 && n > 0 {
                    (n_, m_) = (true, false);
                } else if n < 0 && m < 0 {
                    (n_, m_) = (n > m, n <= m);
                } else {
                    (n_, m_) = (n < m, n >= m);
                }
            }
            let one_u2 = self.sub_(&self.one(), &self.ipow(&u, 2));
            let (ff, uu) = if n_ {
                let p = self.pow_(&one_u2, &self.rat_(n - 1, 2));
                (
                    self.neg_(&self.mul_(vec![p, self.ipow(&u, m)])),
                    self.cos_(&ax_of(self, &a, x)),
                )
            } else {
                let _ = m_;
                let p = self.pow_(&one_u2, &self.rat_(m - 1, 2));
                (
                    self.mul_(vec![self.ipow(&u, n), p]),
                    self.sin_(&ax_of(self, &a, x)),
                )
            };
            let fi = self.integrate_default(&ff, &u)?;
            let fx = self.subs_(&fi, &u, &uu)?;
            return piecewise(self.div_(&fx, &a)).map(Some);
        }
        let (sx, cx) = (self.sin_(x), self.cos_(x));
        let n_ = n.abs() > m.abs();
        let m_ = m.abs() > n.abs();
        let mut res = self.zero();
        if n_ {
            if m > 0 {
                let mut terms = vec![];
                for i in 0..=(m / 2) {
                    let c = self.mul_(vec![
                        self.ipow(&self.int(-1), i),
                        self.func_(Func::Binomial, vec![self.int(m / 2), self.int(i)]),
                    ]);
                    terms.push(self.mul_(vec![c, self.sin_pow_integrate(n + 2 * i, x)?]));
                }
                res = self.add_(terms);
            } else if m == 0 {
                res = self.sin_pow_integrate(n, x)?;
            } else {
                let t1 = self.mul_(vec![
                    self.rat_(-1, m + 1),
                    self.ipow(&cx, m + 1),
                    self.ipow(&sx, n - 1),
                ]);
                let g = self.mul_(vec![self.ipow(&cx, m + 2), self.ipow(&sx, n - 2)]);
                let t2 = self
                    .trigintegrate(&g, x, Conds::Piecewise)?
                    .unwrap_or_else(|| self.nan());
                res = self.add_(vec![t1, self.mul_(vec![self.rat_(n - 1, m + 1), t2])]);
            }
        } else if m_ {
            if n > 0 {
                let mut terms = vec![];
                for i in 0..=(n / 2) {
                    let c = self.mul_(vec![
                        self.ipow(&self.int(-1), i),
                        self.func_(Func::Binomial, vec![self.int(n / 2), self.int(i)]),
                    ]);
                    terms.push(self.mul_(vec![c, self.cos_pow_integrate(m + 2 * i, x)?]));
                }
                res = self.add_(terms);
            } else if n == 0 {
                res = self.cos_pow_integrate(m, x)?;
            } else {
                let t1 = self.mul_(vec![
                    self.rat_(1, n + 1),
                    self.ipow(&cx, m - 1),
                    self.ipow(&sx, n + 1),
                ]);
                let g = self.mul_(vec![self.ipow(&cx, m - 2), self.ipow(&sx, n + 2)]);
                let t2 = self
                    .trigintegrate(&g, x, Conds::Piecewise)?
                    .unwrap_or_else(|| self.nan());
                res = self.add_(vec![t1, self.mul_(vec![self.rat_(m - 1, n + 1), t2])]);
            }
        } else if m == n {
            let s2 = self.mul_(vec![
                self.sin_(&self.mul_(vec![self.int(2), x.clone()])),
                self.half(),
            ]);
            res = self.integrate_default(&self.ipow(&s2, m), x)?;
        } else if m == -n {
            if n < 0 {
                let t1 = self.mul_(vec![
                    self.rat_(1, n + 1),
                    self.ipow(&cx, m - 1),
                    self.ipow(&sx, n + 1),
                ]);
                let g = self.mul_(vec![self.ipow(&cx, m - 2), self.ipow(&sx, n + 2)]);
                let t2 = self.integrate_default(&g, x)?;
                res = self.add_(vec![t1, self.mul_(vec![self.rat_(m - 1, n + 1), t2])]);
            } else {
                let t1 = self.mul_(vec![
                    self.rat_(-1, m + 1),
                    self.ipow(&cx, m + 1),
                    self.ipow(&sx, n - 1),
                ]);
                let g = self.mul_(vec![self.ipow(&cx, m + 2), self.ipow(&sx, n - 2)]);
                let t2 = self.integrate_default(&g, x)?;
                res = self.add_(vec![t1, self.mul_(vec![self.rat_(n - 1, m + 1), t2])]);
            }
        }
        let r = self.div_(&self.subs_(&res, x, &ax_of(self, &a, x))?, &a);
        piecewise(r).map(Some)
    }
}

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub(crate) trait TrigonometryContextInternal {
    fn sin_(&self, e: &Expr) -> Expr;
    fn cos_(&self, e: &Expr) -> Expr;
    fn ipow(&self, b: &Expr, n: i64) -> Expr;
    fn rat_(&self, p: i64, q: i64) -> Expr;
    fn integrate_default(&self, f: &Expr, x: &Expr) -> Result<Expr>;
    /// `_sin_pow_integrate(n, x)`.
    fn sin_pow_integrate(&self, n: i64, x: &Expr) -> Result<Expr>;
    /// `_cos_pow_integrate(n, x)`.
    fn cos_pow_integrate(&self, n: i64, x: &Expr) -> Result<Expr>;
}

impl TrigonometryContextInternal for crate::Context {
    fn sin_(&self, e: &Expr) -> Expr {
        self.func_(Func::Sin, vec![e.clone()])
    }
    fn cos_(&self, e: &Expr) -> Expr {
        self.func_(Func::Cos, vec![e.clone()])
    }
    fn ipow(&self, b: &Expr, n: i64) -> Expr {
        self.pow_(b, &self.int(n))
    }
    fn rat_(&self, p: i64, q: i64) -> Expr {
        self.div_(&self.int(p), &self.int(q))
    }
    fn integrate_default(&self, f: &Expr, x: &Expr) -> Result<Expr> {
        self.integrate_kw(f, x, &EvalKw::default_kw(Conds::Piecewise))
    }
    fn sin_pow_integrate(&self, n: i64, x: &Expr) -> Result<Expr> {
        let (sx, cx) = (self.sin_(x), self.cos_(x));
        if n > 0 {
            if n == 1 {
                return Ok(self.neg_(&cx));
            }
            let t1 = self.mul_(vec![self.rat_(-1, n), cx, self.ipow(&sx, n - 1)]);
            let t2 = self.mul_(vec![self.rat_(n - 1, n), self.sin_pow_integrate(n - 2, x)?]);
            return Ok(self.add_(vec![t1, t2]));
        }
        if n < 0 {
            if n == -1 {
                let f = self.div_(&self.one(), &sx);
                return Ok(self
                    .trigintegrate(&f, x, Conds::Piecewise)?
                    .unwrap_or_else(|| self.nan()));
            }
            let t1 = self.mul_(vec![self.rat_(1, n + 1), cx, self.ipow(&sx, n + 1)]);
            let t2 = self.mul_(vec![
                self.rat_(n + 2, n + 1),
                self.sin_pow_integrate(n + 2, x)?,
            ]);
            return Ok(self.add_(vec![t1, t2]));
        }
        Ok(x.clone())
    }
    fn cos_pow_integrate(&self, n: i64, x: &Expr) -> Result<Expr> {
        let (sx, cx) = (self.sin_(x), self.cos_(x));
        if n > 0 {
            if n == 1 {
                return Ok(sx);
            }
            let t1 = self.mul_(vec![self.rat_(1, n), sx, self.ipow(&cx, n - 1)]);
            let t2 = self.mul_(vec![self.rat_(n - 1, n), self.cos_pow_integrate(n - 2, x)?]);
            return Ok(self.add_(vec![t1, t2]));
        }
        if n < 0 {
            if n == -1 {
                let f = self.div_(&self.one(), &cx);
                return Ok(self
                    .trigintegrate(&f, x, Conds::Piecewise)?
                    .unwrap_or_else(|| self.nan()));
            }
            let t1 = self.mul_(vec![self.rat_(-1, n + 1), sx, self.ipow(&cx, n + 1)]);
            let t2 = self.mul_(vec![
                self.rat_(n + 2, n + 1),
                self.cos_pow_integrate(n + 2, x)?,
            ]);
            return Ok(self.add_(vec![t1, t2]));
        }
        Ok(x.clone())
    }
}
