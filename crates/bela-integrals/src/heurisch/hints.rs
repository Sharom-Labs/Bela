//! The terms `heurisch(f, x, hints=[])` adds for special functions: `li`
//! and `Ei` for `li`, `erf` and `erfi` for exponentials of quadratics,
//! `asinh`, `asin`, `log` and `atan` for square roots of quadratics.
//!
//! Ported from SymPy 1.14 (`sympy/integrals/heurisch.py`), Copyright (c)
//! SymPy Development Team, BSD-3-Clause.
#[allow(unused_imports)]
use crate::prelude::*;

use crate::assume::{Fact, ask};
use crate::build::matching::Repl;
use crate::error::{Error, Result};
use crate::expr::{Expr, Func, Node, Special};
use crate::number::Number;

use super::DiffCache;
use crate::manual::util::mget;

fn req(m: &Repl, w: &Expr) -> Result<Expr> {
    mget(m, w).ok_or_else(|| Error::Key(w.to_string()))
}

fn add_term(terms: &mut Vec<Expr>, e: Expr) {
    if !terms.contains(&e) {
        terms.push(e);
    }
}

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub(crate) trait HeurischHintsContextInternal {
    fn heurisch_hints(&self, terms: &mut Vec<Expr>, x: &Expr, dcache: &mut DiffCache)
    -> Result<()>;
}

impl HeurischHintsContextInternal for crate::Context {
    fn heurisch_hints(
        &self,
        terms: &mut Vec<Expr>,
        x: &Expr,
        dcache: &mut DiffCache,
    ) -> Result<()> {
        let xs = std::slice::from_ref(x);
        let wa = self.mwild("a", xs)?;
        let wb = self.mwild("b", xs)?;
        let wc = self.mwild("c", xs)?;
        let int = |k: i64| self.int(k);
        let pos = |e: &Expr| ask(e, Fact::Positive) == Some(true);
        let neg = |e: &Expr| ask(e, Fact::Negative) == Some(true);
        let x2 = self.pow_(x, &int(2));
        let pi = self.special(Special::Pi);
        for g in terms.clone() {
            match g.node() {
                Node::Func(Func::LogIntegral, args) => {
                    let pat = self.mul_(vec![wa.clone(), self.pow_(x, &wb)]);
                    if let Some(m) = self.pattern_match(&args[0], &pat, false)? {
                        let (a, b) = (req(&m, &wa)?, req(&m, &wb)?);
                        let axb = self.mul_(vec![a.clone(), self.pow_(x, &b)]);
                        let ei = self.mf(
                            Func::Ei,
                            &self.div_(
                                &self.mul_(vec![
                                    self.add_(vec![b.clone(), int(1)]),
                                    self.mf(Func::Log, &axb),
                                ]),
                                &b,
                            ),
                        );
                        let t = self.mul_(vec![
                            x.clone(),
                            self.sub_(
                                &self.mf(Func::LogIntegral, &axb),
                                &self.mul_(vec![self.pow_(&axb, &self.div_(&int(-1), &b)), ei]),
                            ),
                        ]);
                        add_term(terms, t);
                    }
                }
                Node::Func(Func::Exp, args) => {
                    let arg = &args[0];
                    if let Some(m) =
                        self.pattern_match(arg, &self.mul_(vec![wa.clone(), x2.clone()]), false)?
                    {
                        let a = req(&m, &wa)?;
                        let t = if pos(&a) {
                            self.mf(Func::Erfi, &self.mul_(vec![self.msqrt(&a), x.clone()]))
                        } else {
                            // M[a].is_negative or unknown
                            self.mf(
                                Func::Erf,
                                &self.mul_(vec![self.msqrt(&self.neg_(&a)), x.clone()]),
                            )
                        };
                        add_term(terms, t);
                    }
                    let quad = self.add_(vec![
                        self.mul_(vec![wa.clone(), x2.clone()]),
                        self.mul_(vec![wb.clone(), x.clone()]),
                        wc.clone(),
                    ]);
                    if let Some(m) = self.pattern_match(arg, &quad, false)? {
                        let (a, b, c) = (req(&m, &wa)?, req(&m, &wb)?, req(&m, &wc)?);
                        let pre = self.mul_(vec![
                            self.msqrt(&self.mul_(vec![self.div_(&pi, &int(4)), self.neg_(&a)])),
                            self.mf(
                                Func::Exp,
                                &self.sub_(
                                    &c,
                                    &self.div_(
                                        &self.pow_(&b, &int(2)),
                                        &self.mul_(vec![int(4), a.clone()]),
                                    ),
                                ),
                            ),
                        ]);
                        if pos(&a) {
                            let sa = self.msqrt(&a);
                            let arg = self.add_(vec![
                                self.mul_(vec![sa.clone(), x.clone()]),
                                self.div_(&b, &self.mul_(vec![int(2), sa])),
                            ]);
                            add_term(terms, self.mul_(vec![pre, self.mf(Func::Erfi, &arg)]));
                        } else if neg(&a) {
                            let sa = self.msqrt(&self.neg_(&a));
                            let arg = self.sub_(
                                &self.mul_(vec![sa.clone(), x.clone()]),
                                &self.div_(&b, &self.mul_(vec![int(2), sa])),
                            );
                            add_term(terms, self.mul_(vec![pre, self.mf(Func::Erf, &arg)]));
                        }
                    }
                    let lpat =
                        self.mul_(vec![wa.clone(), self.pow_(&self.mf(Func::Log, x), &int(2))]);
                    if let Some(m) = self.pattern_match(arg, &lpat, false)? {
                        let a = req(&m, &wa)?;
                        let lx = self.mf(Func::Log, x);
                        if pos(&a) {
                            let sa = self.msqrt(&a);
                            let arg = self.add_(vec![
                                self.mul_(vec![sa.clone(), lx.clone()]),
                                self.div_(&int(1), &self.mul_(vec![int(2), sa])),
                            ]);
                            add_term(terms, self.mf(Func::Erfi, &arg));
                        }
                        if neg(&a) {
                            let sa = self.msqrt(&self.neg_(&a));
                            let arg = self.sub_(
                                &self.mul_(vec![sa.clone(), lx]),
                                &self.div_(&int(1), &self.mul_(vec![int(2), sa])),
                            );
                            add_term(terms, self.mf(Func::Erf, &arg));
                        }
                    }
                }
                Node::Pow([base, ex]) => {
                    let half_power = match ex.as_number() {
                        Some(Number::Rational(r)) => *r.denom() == 2.into(),
                        _ => false,
                    };
                    if !half_power {
                        continue;
                    }
                    let p1 = self.add_(vec![self.mul_(vec![wa.clone(), x2.clone()]), wb.clone()]);
                    if let Some(m) = self.pattern_match(base, &p1, false)? {
                        let (a, b) = (req(&m, &wa)?, req(&m, &wb)?);
                        if pos(&b) {
                            if pos(&a) {
                                let t = self.mf(
                                    Func::Asinh,
                                    &self.mul_(vec![self.msqrt(&self.div_(&a, &b)), x.clone()]),
                                );
                                add_term(terms, t);
                            } else if neg(&a) {
                                let t = self.mf(
                                    Func::Asin,
                                    &self.mul_(vec![
                                        self.msqrt(&self.neg_(&self.div_(&a, &b))),
                                        x.clone(),
                                    ]),
                                );
                                add_term(terms, t);
                            }
                        }
                    }
                    let p2 = self.sub_(&self.mul_(vec![wa.clone(), x2.clone()]), &wb);
                    if let Some(m) = self.pattern_match(base, &p2, false)? {
                        let (a, b) = (req(&m, &wa)?, req(&m, &wb)?);
                        if pos(&b) {
                            let q = self.sub_(&self.mul_(vec![a.clone(), x2.clone()]), &b);
                            if pos(&a) {
                                let df = self.div_(&int(1), &self.msqrt(&q));
                                let f = self.div_(
                                    &self.mf(
                                        Func::Log,
                                        &self.add_(vec![
                                            self.mul_(vec![int(2), self.msqrt(&a), self.msqrt(&q)]),
                                            self.mul_(vec![int(2), a.clone(), x.clone()]),
                                        ]),
                                    ),
                                    &self.msqrt(&a),
                                );
                                // hack: F.diff(x) doesn't automatically
                                // simplify to f
                                dcache.cache.insert(f.clone(), df);
                                add_term(terms, f);
                            } else if neg(&a) {
                                let sa = self.msqrt(&self.neg_(&a));
                                let t = self.mul_(vec![
                                    self.div_(&self.neg_(&b), &int(2)),
                                    sa.clone(),
                                    self.mf(
                                        Func::Atan,
                                        &self
                                            .div_(&self.mul_(vec![sa, x.clone()]), &self.msqrt(&q)),
                                    ),
                                ]);
                                add_term(terms, t);
                            }
                        }
                    }
                }
                _ => {}
            }
        }
        Ok(())
    }
}
