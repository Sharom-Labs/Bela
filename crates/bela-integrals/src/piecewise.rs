//! Integration of `Piecewise` (`sympy/functions/elementary/piecewise.py`):
//! `Piecewise._eval_integral` (a continuous antiderivative),
//! `Piecewise._eval_interval`, `_handle_irel` (conditions free of the
//! variable) and `_clip`.
//!
//! Ported from SymPy 1.14, Copyright (c) SymPy Development Team,
//! BSD-3-Clause.
#[allow(unused_imports)]
use crate::prelude::*;
#[allow(unused_imports)]
use bela_sets::prelude::*;
use bela_simplify::prelude::PwintervalsContext as _;
#[allow(unused_imports)]
use bela_simplify::prelude::*;

use crate::error::{Error, Result};
use crate::expr::{Compound, Expr, Func, Node, Special};
use crate::hash::ExprMap;
use crate::traverse::post_order;

mod by_place;

use std::cell::RefCell;

use super::integral::EvalKw;

const UNDEFINED_REGION: &str = "Can't integrate across undefined region.";

fn is_piecewise(e: &Expr) -> bool {
    matches!(e.node(), Node::Func(Func::Piecewise, _))
}

fn is_special(e: &Expr, s: Special) -> bool {
    matches!(e.node(), Node::Special(t) if *t == s)
}

/// SymPy's `_illegal`: `nan`, `oo`, `-oo` and `zoo`.
fn has_illegal(e: &Expr) -> bool {
    post_order(std::slice::from_ref(e)).iter().any(|n| {
        matches!(
            n.node(),
            Node::Special(
                Special::NaN
                    | Special::Infinity
                    | Special::NegativeInfinity
                    | Special::ComplexInfinity
            )
        )
    })
}

/// A piece of `done`: `(a, b, index into abei or -1)`.
type Done = (Expr, Expr, i64);

/// How `_handle_irel` treats each specialized Piecewise.
pub(crate) enum Handler<'a> {
    /// With the antiderivatives found so far: several truth values can choose
    /// the same piece.
    Integral(&'a EvalKw, &'a RefCell<ExprMap<Expr>>),
    Interval(&'a Expr, &'a Expr),
}

#[cfg(test)]
#[path = "piecewise/tests.rs"]
mod tests;

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub(crate) trait PiecewiseContextInternal {
    /// `f` with every inequality periodic in `x` inside it (`sin(x) >= 0`)
    /// replaced by its solution on the finite interval between `a` and `b`,
    /// where the two agree. Over all reals such a condition holds on
    /// infinitely many intervals, so no finite list of pieces describes it.
    fn pw_restrict_periodic(&self, f: &Expr, x: &Expr, a: &Expr, b: &Expr) -> Result<Expr>;
    fn ipw_pairs(&self, pw: &Expr) -> Vec<(Expr, Expr)>;
    /// `_clip(A, B, k)`: `B` split into the part covered by `A` (keyed `k`)
    /// and the rest (keyed -1).
    fn pw_clip(&self, aa: (&Expr, &Expr), bb: (&Expr, &Expr), k: i64) -> Vec<Done>;
    /// The pieces of `[lo, hi]` covered by the intervals `pieces`, keyed
    /// to the index of the first piece that covers them (-1 for none).
    fn pw_done(&self, pieces: &[(Expr, Expr)], lo: &Expr, hi: &Expr) -> Vec<Done>;
    /// The handler of `_handle_irel` applied to `ipw`.
    fn pw_handle(&self, ipw: &Expr, x: &Expr, h: &Handler) -> Result<Expr>;
    /// All of `conditions` on a single symbol, one of which sets it equal to a
    /// value: whether the others hold there. None if there is no such one.
    fn at_an_equal_value(&self, conditions: &[Expr], symbols: &[Expr]) -> Result<Option<Expr>>;
    /// `Piecewise._handle_irel(x, handler)`: None when the conditions
    /// depend only on `x`, else a Piecewise over the truth values of the
    /// relationals free of `x`.
    fn pw_handle_irel(&self, pw: &Expr, x: &Expr, h: &Handler) -> Result<Option<Expr>>;
    /// Whether `lo` and `hi` are the same where none of the inequations
    /// `unequal` holds, so that an integral between them is zero there.
    fn is_point_without(&self, unequal: &[Expr], x: &Expr, lo: &Expr, hi: &Expr) -> bool;
    /// `Piecewise._eval_integral(x, **kwargs)`: the antiderivative that is
    /// continuous across the pieces.
    fn piecewise_eval_integral(&self, pw: &Expr, x: &Expr, kw: &EvalKw) -> Result<Expr>;
    fn piecewise_eval_integral_(
        &self,
        pw: &Expr,
        x: &Expr,
        kw: &EvalKw,
        first: bool,
    ) -> Result<Expr>;
    /// `Piecewise._eval_interval(x, a, b)`.
    fn piecewise_eval_interval(
        &self,
        pw: &Expr,
        x: &Expr,
        a: Option<&Expr>,
        b: Option<&Expr>,
    ) -> Result<Expr>;
    fn piecewise_eval_interval_(
        &self,
        pw: &Expr,
        x: &Expr,
        lo: &Expr,
        hi: &Expr,
        first: bool,
    ) -> Result<Expr>;
    /// The value by the place of a parameter among the ends of the `pieces`
    /// (see [`by_place`]).
    fn pw_by_place(
        &self,
        pieces: &[(Expr, Expr)],
        abei: &[(Expr, Expr, Expr, usize)],
        x: &Expr,
        lo: &Expr,
        hi: &Expr,
    ) -> Result<Option<Expr>>;
    /// `_eval_interval` with limits of unknown order: both orders, as a
    /// Piecewise on `lo < hi`.
    fn pw_interval_symbolic(&self, pw: &Expr, x: &Expr, lo: &Expr, hi: &Expr) -> Result<Expr>;
    /// `e.replace(Min/Max, lambda m: m.func(*m.args))`: every `Min` and
    /// `Max` evaluated again.
    fn touch_minmax(&self, e: &Expr) -> Result<Expr>;
}

impl PiecewiseContextInternal for crate::Context {
    fn pw_restrict_periodic(&self, f: &Expr, x: &Expr, a: &Expr, b: &Expr) -> Result<Expr> {
        let real = |e: &Expr| {
            let known = crate::assume::facts(e);
            known.real() == Some(true) && known.finite() == Some(true)
        };
        if !real(a) || !real(b) {
            return Ok(f.clone());
        }
        let mut solved: ExprMap<Expr> = ExprMap::default();
        for relation in post_order(std::slice::from_ref(f)) {
            let Node::Compound(
                Compound::StrictLessThan
                | Compound::LessThan
                | Compound::StrictGreaterThan
                | Compound::GreaterThan,
                sides,
            ) = relation.node()
            else {
                continue;
            };
            let difference = self.sub(&sides[0], &sides[1])?;
            if !self.free_symbols(&difference).contains(x)
                || !matches!(self.periodicity(&difference, x, false)?, Some(p) if !p.is_zero())
            {
                continue;
            }
            let interval = if self.is_lt(a, b) == Some(true) {
                self.interval(a, b, false, false)?
            } else if self.is_lt(b, a) == Some(true) {
                self.interval(b, a, false, false)?
            } else {
                return Ok(f.clone());
            };
            // An unsolved inequality stays; the piecewise code declines it. With
            // a parameter in it the solver can fail to order the roots.
            match self.solve_univariate_inequality_full(&relation, x, true, &interval, false) {
                Ok(solution) => {
                    solved.insert(relation.clone(), solution);
                }
                Err(
                    Error::NotImplemented(_)
                    | Error::Unsupported(_)
                    | Error::Type(_)
                    | Error::RelationalTruth(_),
                ) => {
                    let _ = crate::build::take_pending_error();
                }
                Err(err) => return Err(err),
            }
        }
        Ok(if solved.is_empty() {
            f.clone()
        } else {
            self.xreplace_one(f, &solved)
        })
    }
    fn ipw_pairs(&self, pw: &Expr) -> Vec<(Expr, Expr)> {
        pw.args()
            .iter()
            .map(|p| (p.args()[0].clone(), p.args()[1].clone()))
            .collect()
    }
    fn pw_clip(&self, aa: (&Expr, &Expr), bb: (&Expr, &Expr), k: i64) -> Vec<Done> {
        let (a, b) = bb;
        let (c, d) = aa;
        let mn = |p: &Expr, q: &Expr| self.func_(Func::Min, vec![p.clone(), q.clone()]);
        let mx = |p: &Expr, q: &Expr| self.func_(Func::Max, vec![p.clone(), q.clone()]);
        let c = mn(&mx(c, a), b);
        let d = mn(&mx(d, a), b);
        let a = mn(a, b);
        let mut p: Vec<Done> = vec![];
        if a != c {
            p.push((a.clone(), c.clone(), -1));
        }
        if c != d {
            p.push((c.clone(), d.clone(), k));
        }
        if *b != d {
            if d == c && p.last().is_some_and(|l| l.2 == -1) {
                let l = p.last_mut().unwrap();
                l.1 = b.clone();
            } else {
                p.push((d, b.clone(), -1));
            }
        }
        p
    }
    fn pw_done(&self, pieces: &[(Expr, Expr)], lo: &Expr, hi: &Expr) -> Vec<Done> {
        let (oo, noo) = (self.oo(), self.neg_oo());
        let mut done: Vec<Done> = vec![(lo.clone(), hi.clone(), -1)];
        for (k, p) in pieces.iter().enumerate() {
            if p.0 == noo && p.1 == oo {
                for d in done.iter_mut() {
                    if d.2 == -1 {
                        d.2 = k as i64;
                    }
                }
                break;
            }
            for j in (0..done.len()).rev() {
                if done[j].2 == -1 {
                    let (a, b) = (done[j].0.clone(), done[j].1.clone());
                    let clipped = self.pw_clip((&p.0, &p.1), (&a, &b), k as i64);
                    done.splice(j..j + 1, clipped);
                }
            }
        }
        done.retain(|(a, b, _)| a != b);
        done
    }
    fn pw_handle(&self, ipw: &Expr, x: &Expr, h: &Handler) -> Result<Expr> {
        match h {
            Handler::Integral(kw, found) => {
                if is_piecewise(ipw) {
                    return self.piecewise_eval_integral_(ipw, x, kw, false);
                }
                if let Some(known) = found.borrow().get(ipw) {
                    return Ok(known.clone());
                }
                let value = self.integrate_kw(ipw, x, kw)?;
                found.borrow_mut().insert(ipw.clone(), value.clone());
                Ok(value)
            }
            Handler::Interval(lo, hi) => {
                if is_piecewise(ipw) {
                    // The limits aren't in order yet: this comes before that.
                    // No condition without `x` is left, so it ends.
                    match self.piecewise_eval_interval_(ipw, x, lo, hi, true) {
                        // One case without a value leaves the others theirs.
                        Err(Error::InvalidArgument(m)) if m == UNDEFINED_REGION => Ok(self.nan()),
                        r => r,
                    }
                } else {
                    self.eval_interval(ipw, x, Some(lo), Some(hi))
                }
            }
        }
    }
    fn at_an_equal_value(&self, conditions: &[Expr], symbols: &[Expr]) -> Result<Option<Expr>> {
        let [symbol] = symbols else { return Ok(None) };
        let Some((equality, value)) = conditions.iter().find_map(|e| match e.node() {
            Node::Compound(Compound::Equality, s) if s[0] == *symbol => Some((e, &s[1])),
            _ => None,
        }) else {
            return Ok(None);
        };
        if self.has_free_expr(value, symbol) {
            return Ok(None);
        }
        let mut rest = vec![equality.clone()];
        for e in conditions.iter().filter(|e| *e != equality) {
            rest.push(self.subs_(e, symbol, value)?);
        }
        self.and_or(true, rest).map(Some)
    }
    fn pw_handle_irel(&self, pw: &Expr, x: &Expr, h: &Handler) -> Result<Option<Expr>> {
        let mut irel: Vec<Expr> = vec![];
        for n in post_order(std::slice::from_ref(pw)) {
            if matches!(n.node(), Node::Compound(k, _) if k.is_relational())
                && !self.free_symbols(&n).contains(x)
                && !irel.contains(&n)
            {
                irel.push(n);
            }
        }
        if irel.is_empty() {
            return Ok(None);
        }
        crate::order::ordered(&mut irel);
        let n = irel.len();
        let mut args: Vec<(Expr, Vec<Expr>)> = vec![];
        let mut exprinorder: Vec<Expr> = vec![];
        let mut expr = self.zero();
        let mut over_a_point = false;
        let tru = self.special(Special::True);
        for mask in 0..(1u64 << n) {
            // `product((1, 0), repeat=n)`: ones first, the first relational
            // varying slowest.
            let truth: Vec<bool> = (0..n).map(|i| (mask >> (n - 1 - i)) & 1 == 0).collect();
            let reps: ExprMap<Expr> = irel
                .iter()
                .zip(&truth)
                .map(|(r, t)| (r.clone(), self.boolean(*t)))
                .collect();
            let mut cond = if !truth.contains(&true) {
                None
            } else {
                let andargs: Vec<Expr> = irel
                    .iter()
                    .zip(&truth)
                    .filter(|(_, t)| **t)
                    .map(|(r, _)| r.clone())
                    .collect();
                let mut free: Vec<Expr> = vec![];
                for a in &andargs {
                    for s in self.free_symbols(a) {
                        if !free.contains(&s) {
                            free.push(s);
                        }
                    }
                }
                // Solving over the reals loses the values where a side isn't
                // real, `Ne(log(a), 0)` also holds for a negative `a`, and
                // those where the symbol isn't: `Ne(a**2, 0)` for `a = I`.
                // Only an inequality implies that its sides are real, and an
                // end of the interval is.
                let for_real_numbers = |a: &Expr| {
                    !matches!(
                        a.node(),
                        Node::Compound(Compound::Equality | Compound::Unequality, _)
                    )
                };
                let real_symbol = free.len() == 1
                    && (crate::assume::facts(&free[0]).extended_real() == Some(true)
                        || matches!(h, Handler::Interval(lo, hi)
                            if [lo, hi].iter().any(|e| crate::has(e, &free[0])))
                        || andargs.iter().any(for_real_numbers));
                let real_sides = real_symbol && {
                    let r = self.dummy(None, &[(crate::assume::Fact::Real, true)], None)?;
                    andargs.iter().all(|a| {
                        a.args().iter().all(|side| {
                            let (num, den) =
                                self.as_numer_denom(&self.xreplace1(side, &free[0], &r));
                            [num, den]
                                .iter()
                                .all(|e| crate::assume::facts(e).extended_real() == Some(true))
                        })
                    })
                };
                let t = if real_sides {
                    match self.reduce_inequalities(&andargs, &free) {
                        Ok(t) => t,
                        Err(
                            Error::InvalidArgument(_)
                            | Error::NotImplemented(_)
                            | Error::Unsupported(_),
                        ) => {
                            let parts = andargs
                                .iter()
                                .map(|a| self.solve_inequality_(a, &free[0], true))
                                .collect::<Result<Vec<_>>>()?;
                            self.and_or(true, parts)?
                        }
                        // Bounds with a parameter that can't be put in order.
                        Err(Error::Type(_) | Error::RelationalTruth(_)) => {
                            let _ = crate::build::take_pending_error();
                            self.and_or(true, andargs.clone())?
                        }
                        Err(e) => return Err(e),
                    }
                } else if let Some(at_value) = self.at_an_equal_value(&andargs, &free)? {
                    at_value
                } else {
                    self.and_or(true, andargs.clone())?
                };
                // A periodic condition holds on a lattice of intervals. An
                // integral over its variable can solve the inequality on
                // its own interval, but not read that membership.
                let membership =
                    |e: &Expr| matches!(e.node(), Node::Compound(Compound::Contains, _));
                let t = if crate::traverse::has_where(&t, membership) {
                    self.and_or(true, andargs)?
                } else {
                    t
                };
                if is_special(&t, Special::False) {
                    continue;
                }
                Some(t)
            };
            // `self.xreplace(reps)` raises what rebuilding raises
            // (`hermite(-1, 4)`: ValueError).
            let replaced = crate::subs::xreplace(std::slice::from_ref(pw), &reps)?
                .pop()
                .unwrap();
            expr = self.pw_handle(&replaced, x, h)?;
            if let Handler::Interval(lo, hi) = h
                && !truth.contains(&true)
                && crate::undefined(&expr)
                && self.is_point_without(&irel, x, lo, hi)
            {
                over_a_point = true;
            }
            if is_piecewise(&expr) && expr.args().len() == 1 {
                let (e, ec) = (
                    expr.args()[0].args()[0].clone(),
                    expr.args()[0].args()[1].clone(),
                );
                expr = e;
                cond = Some(self.and_or(true, vec![ec, cond.unwrap_or_else(|| tru.clone())])?);
            }
            if let Some(c) = cond {
                match args.iter_mut().find(|(e, _)| *e == expr) {
                    Some((_, cs)) => cs.push(c),
                    None => args.push((expr.clone(), vec![c])),
                }
                exprinorder.push(expr.clone());
            }
        }
        let mut pairs = vec![];
        let mut seen: Vec<Expr> = vec![];
        for e in exprinorder {
            if seen.contains(&e) {
                continue;
            }
            seen.push(e.clone());
            let cs = args.iter().find(|(k, _)| *k == e).unwrap().1.clone();
            pairs.push((e, self.and_or(false, cs)?));
        }
        if over_a_point {
            // The value there is zero, but it isn't for all other values.
            let equal = irel
                .iter()
                .map(|r| self.relational(Compound::Equality, &r.args()[0], &r.args()[1]))
                .collect::<Result<Vec<_>>>()?;
            pairs.push((self.zero(), self.and_or(true, equal)?));
        } else {
            pairs.push((expr, tru));
        }
        Ok(Some(self.piecewise(pairs, true)))
    }
    fn is_point_without(&self, unequal: &[Expr], x: &Expr, lo: &Expr, hi: &Expr) -> bool {
        use crate::heurisch::wrapper::HeurischWrapperContextInternal as _;
        let mut equations = vec![];
        for r in unequal {
            let Node::Compound(Compound::Unequality, sides) = r.node() else {
                return false;
            };
            equations.push(self.sub_(&sides[0], &sides[1]));
        }
        let solutions = self.heurisch_solve_dict(equations, x);
        let _ = crate::build::take_pending_error();
        solutions.is_ok_and(|solutions| {
            !solutions.is_empty()
                && solutions.iter().all(|values| {
                    let at = |e: &Expr| self.subs_dict(e, values);
                    at(lo).ok().is_some_and(|lo| at(hi).ok() == Some(lo))
                })
        })
    }
    fn piecewise_eval_integral(&self, pw: &Expr, x: &Expr, kw: &EvalKw) -> Result<Expr> {
        self.piecewise_eval_integral_(pw, x, kw, true)
    }
    fn piecewise_eval_integral_(
        &self,
        pw: &Expr,
        x: &Expr,
        kw: &EvalKw,
        first: bool,
    ) -> Result<Expr> {
        if first {
            let mut found = ExprMap::default();
            let pairs = self.ipw_pairs(pw);
            if super::dispatch::is_whole() && pairs.iter().all(|(_, cond)| !super::has(cond, x)) {
                let pieces = pairs.into_iter().map(|(e, _)| e).collect();
                let value = |e: &Expr| self.integrate_kw(e, x, kw);
                match super::dispatch::all_or_none(pieces, value)? {
                    Some(values) => found = values,
                    None => return self.integral_indef(pw, x),
                }
            }
            let handler = Handler::Integral(kw, &RefCell::new(found));
            if let Some(r) = self.pw_handle_irel(pw, x, &handler)? {
                return Ok(r);
            }
        }
        let pairs = self.ipw_pairs(pw);
        let Some(mut abei) = intervals_of(self, &pairs, x)? else {
            return self.integral_indef(pw, x);
        };
        let pieces: Vec<(Expr, Expr)> = abei
            .iter()
            .map(|(a, b, _, _)| (a.clone(), b.clone()))
            .collect();
        let (oo, noo) = (self.oo(), self.neg_oo());
        let done = self.pw_done(&pieces, &noo, &oo);
        let undefined = done.iter().any(|d| d.2 == -1);
        if undefined {
            abei.push((noo.clone(), oo.clone(), self.nan(), usize::MAX));
        }
        let entry = |i: i64| -> &(Expr, Expr, Expr, usize) {
            if i < 0 {
                abei.last().unwrap()
            } else {
                &abei[i as usize]
            }
        };
        let mut out = vec![];
        let mut sum: Option<Expr> = None;
        for (a, b, i) in &done {
            let (_, _, e, idx) = entry(*i);
            let anti = self.integrate_kw(e, x, kw)?;
            sum = Some(match sum {
                None => anti.clone(),
                Some(s) => {
                    let s = self.subs_(&s, x, a)?;
                    let e = match self.eval_interval(&anti, x, Some(a), Some(x)) {
                        // The constant that joins the pieces has no value that
                        // can be found, as where `anti` still has an integral
                        // beside other terms: without it the answer would jump.
                        Err(Error::NotImplemented(_)) => return self.integral_indef(pw, x),
                        e => e?,
                    };
                    if has_illegal(&s) || has_illegal(&e) {
                        anti.clone()
                    } else {
                        self.add_(vec![s, e])
                    }
                }
            });
            let cond = if *b == oo {
                self.special(Special::True)
            } else {
                let k = if *idx == usize::MAX {
                    pairs.len() - 1
                } else {
                    *idx
                };
                let c = self.subs_(&pairs[k].1, x, b)?;
                let kind = if is_special(&c, Special::False) {
                    Compound::StrictLessThan
                } else {
                    Compound::LessThan
                };
                self.relational(kind, x, b)?
            };
            out.push((sum.clone().unwrap(), cond));
        }
        Ok(self.piecewise(out, true))
    }
    fn piecewise_eval_interval(
        &self,
        pw: &Expr,
        x: &Expr,
        a: Option<&Expr>,
        b: Option<&Expr>,
    ) -> Result<Expr> {
        match (a, b) {
            (Some(a), Some(b)) => self.piecewise_eval_interval_(pw, x, a, b, true),
            _ => self.expr_eval_interval(pw, x, a, b),
        }
    }
    fn piecewise_eval_interval_(
        &self,
        pw: &Expr,
        x: &Expr,
        lo: &Expr,
        hi: &Expr,
        first: bool,
    ) -> Result<Expr> {
        let (oo, noo) = (self.oo(), self.neg_oo());
        if first {
            if let Some(r) = self.pw_handle_irel(pw, x, &Handler::Interval(lo, hi))? {
                return Ok(r);
            }
            let lt = self.relational(Compound::StrictLessThan, lo, hi)?;
            if is_special(&lt, Special::False) || *lo == oo || *hi == noo {
                let rv = self.piecewise_eval_interval_(pw, x, hi, lo, false)?;
                return Ok(if is_piecewise(&rv) {
                    let pairs = self
                        .ipw_pairs(&rv)
                        .into_iter()
                        .map(|(e, c)| (self.neg_(&e), c))
                        .collect();
                    self.piecewise(pairs, true)
                } else {
                    self.neg_(&rv)
                });
            }
            if !(is_special(&lt, Special::True) || *hi == oo || *lo == noo) {
                return self.pw_interval_symbolic(pw, x, lo, hi);
            }
        }
        let pairs = self.ipw_pairs(pw);
        let Some(abei) = intervals_of(self, &pairs, x)? else {
            let d = self.diff1(pw, x)?;
            return self.integral_opt(&d, x, Some(lo), Some(hi));
        };
        let pieces: Vec<(Expr, Expr)> = abei
            .iter()
            .map(|(a, b, _, _)| (a.clone(), b.clone()))
            .collect();
        if let Some(value) = self.pw_by_place(&pieces, &abei, x, lo, hi)? {
            return Ok(value);
        }
        let done = self.pw_done(&pieces, lo, hi);
        let mut sum = self.zero();
        let mut defined = Vec::new();
        let count = done.len();
        for (position, (a, b, i)) in done.into_iter().enumerate() {
            let contribution = if i == -1 {
                self.nan()
            } else {
                self.eval_interval(&abei[i as usize].2, x, Some(&a), Some(&b))?
            };
            // A gap or undefined contribution is harmless exactly when its
            // clipped interval has zero length. Keep this condition even for
            // an initial gap: a symbolic lower bound can lie inside the
            // following defined piece. Poisoning the sum (or returning nan
            // before seeing that piece) loses those valid parameter values.
            if is_special(&contribution, Special::NaN) {
                // Keep the usual closed upper-endpoint guard for a tail.
                // Internal gaps use equality so coincident Min/Max bounds
                // simplify after the symbolic-limit substitution.
                let empty = if position + 1 == count {
                    self.relational(Compound::LessThan, &b, &a)?
                } else {
                    self.relational(Compound::Equality, &a, &b)?
                };
                if is_special(&empty, Special::False) {
                    return Ok(self.nan());
                }
                if !is_special(&empty, Special::True) {
                    defined.push(empty);
                }
                continue;
            }
            sum = self.add_(vec![sum, contribution]);
        }
        if defined.is_empty() {
            Ok(sum)
        } else {
            let condition = self.and_or(true, defined)?;
            Ok(self.piecewise(
                vec![(sum, condition), (self.nan(), self.special(Special::True))],
                true,
            ))
        }
    }
    fn pw_by_place(
        &self,
        pieces: &[(Expr, Expr)],
        abei: &[(Expr, Expr, Expr, usize)],
        x: &Expr,
        lo: &Expr,
        hi: &Expr,
    ) -> Result<Option<Expr>> {
        if let Some(value) = by_place::beside_a_number(self, pieces, abei, x, lo, hi)? {
            return Ok(Some(value));
        }
        by_place::evaluate(self, pieces, abei, x, lo, hi)
    }
    fn pw_interval_symbolic(&self, pw: &Expr, x: &Expr, lo: &Expr, hi: &Expr) -> Result<Expr> {
        use crate::build::compare::is_comparable;
        let da = self.dummy(Some("lo"), &[], None)?;
        let db = self.dummy(Some("hi"), &[], None)?;
        let a = if is_comparable(lo) {
            lo.clone()
        } else {
            da.clone()
        };
        let b = if is_comparable(hi) {
            hi.clone()
        } else {
            db.clone()
        };
        let pos = self.piecewise_eval_interval_(pw, x, &a, &b, false)?;
        let m = |p: &[(&Expr, &Expr)]| -> ExprMap<Expr> {
            p.iter()
                .map(|(k, v)| ((*k).clone(), (*v).clone()))
                .collect()
        };
        let (mut neg, mut pos) = if a == da && b == db {
            (
                self.neg_(&self.xreplace_one(&pos, &m(&[(&da, hi), (&db, lo)]))),
                self.xreplace_one(&pos, &m(&[(&da, lo), (&db, hi)])),
            )
        } else {
            (
                self.neg_(&self.piecewise_eval_interval_(pw, x, hi, lo, false)?),
                self.xreplace_one(&pos, &m(&[(&da, lo), (&db, hi)])),
            )
        };
        let p = self.dummy(Some(""), &[(crate::assume::Fact::Positive, true)], None)?;
        let is_sym = |e: &Expr| matches!(e.node(), Node::Symbol(_));
        if is_sym(lo) {
            pos = self.xreplace_one(&pos, &m(&[(lo, &self.sub_(hi, &p))]));
            pos = self.xreplace_one(&pos, &m(&[(&p, &self.sub_(hi, lo))]));
            neg = self.xreplace_one(&neg, &m(&[(lo, &self.add_(vec![hi.clone(), p.clone()]))]));
            neg = self.xreplace_one(&neg, &m(&[(&p, &self.sub_(lo, hi))]));
        } else if is_sym(hi) {
            pos = self.xreplace_one(&pos, &m(&[(hi, &self.add_(vec![lo.clone(), p.clone()]))]));
            pos = self.xreplace_one(&pos, &m(&[(&p, &self.sub_(hi, lo))]));
            neg = self.xreplace_one(&neg, &m(&[(hi, &self.sub_(lo, &p))]));
            neg = self.xreplace_one(&neg, &m(&[(&p, &self.sub_(lo, hi))]));
        }
        let neg = self.touch_minmax(&neg)?;
        let pos = self.touch_minmax(&pos)?;
        let tru = self.special(Special::True);
        let rv = if a == da {
            let c = self.relational(Compound::StrictLessThan, lo, hi)?;
            self.piecewise(vec![(pos.clone(), c), (neg.clone(), tru)], true)
        } else {
            let c = self.relational(Compound::StrictLessThan, hi, lo)?;
            self.piecewise(vec![(neg.clone(), c), (pos.clone(), tru)], true)
        };
        if is_special(&rv, Special::NaN) {
            return Err(Error::InvalidArgument(UNDEFINED_REGION.into()));
        }
        if is_piecewise(&pos) || is_piecewise(&neg) {
            return self.piecewise_fold(&rv, None);
        }
        Ok(rv)
    }
    fn touch_minmax(&self, e: &Expr) -> Result<Expr> {
        let mut memo: ExprMap<Expr> = ExprMap::default();
        for n in post_order(std::slice::from_ref(e)) {
            let args: Vec<Expr> = n.args().iter().map(|a| memo[a].clone()).collect();
            let r = match n.node() {
                Node::Func(f @ (Func::Min | Func::Max), _) => self.func_(*f, args),
                _ if args.as_slice() != n.args() => self.rebuild(n.node(), args)?,
                _ => n.clone(),
            };
            memo.insert(n, r);
        }
        Ok(memo.remove(e).unwrap())
    }
}

/// The two ends, the expression, and the number of its pair.
type Interval = (Expr, Expr, Expr, usize);

/// The intervals of the `pairs`, or None if they can't be found. A bound with a
/// parameter, like `asin(p)`, may be one that can't be put in order.
fn intervals_of(
    c: &crate::Context,
    pairs: &[(Expr, Expr)],
    x: &Expr,
) -> Result<Option<Vec<Interval>>> {
    match c.piecewise_intervals(pairs, x, false) {
        Err(Error::Type(_) | Error::RelationalTruth(_)) => {
            let _ = crate::build::take_pending_error();
            Ok(None)
        }
        found => found,
    }
}
