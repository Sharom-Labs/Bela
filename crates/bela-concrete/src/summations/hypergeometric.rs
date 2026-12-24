use super::illegal::divergent_value;
use super::*;
#[allow(unused_imports)]
use crate::prelude::*;
#[allow(unused_imports)]
use bela_polytools::prelude::*;
use bela_simplify::prelude::GammasimpContext as _;
use bela_simplify::prelude::HyperexpandContext as _;
#[allow(unused_imports)]
use bela_simplify::prelude::*;
#[allow(unused_imports)]
use bela_special::prelude::*;

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub trait SummationsHypergeometricContext {
    /// `eval_sum_hyper(f, (i, a, b))`.
    fn eval_sum_hyper(&self, f: &Expr, i: &Expr, a: &Expr, b: &Expr) -> Result<Option<Expr>>;
}

impl SummationsHypergeometricContext for crate::Context {
    fn eval_sum_hyper(&self, f: &Expr, i: &Expr, a: &Expr, b: &Expr) -> Result<Option<Expr>> {
        let is_false = |e: &Expr| matches!(e.node(), Node::Special(Special::False));
        let is_true = |e: &Expr| matches!(e.node(), Node::Special(Special::True));
        if !post_order(std::slice::from_ref(f))
            .iter()
            .any(|n| matches!(n.node(), Node::Func(Func::Piecewise, _)))
            && self.hypersimp(f, i)?.is_none()
        {
            return Ok(None);
        }
        if matches!(self.sub_(b, a).as_number(), Some(Number::Integer(_))) {
            return Ok(None);
        }
        let inf = is_special(b, Special::Infinity);
        let ninf = is_special(a, Special::NegativeInfinity);
        let t = self.boolean(true);
        // `(res, cond)` of a series; the expansion's error if it was
        // needed and couldn't be done.
        let parts = |h: &Hyper| -> Result<(Expr, Expr)> {
            match h {
                Hyper::Zero => Ok((self.zero(), self.boolean(true))),
                Hyper::Series { res, cond, .. } => Ok((res.clone()?, cond.clone())),
            }
        };
        let cond_of = |h: &Hyper| match h {
            Hyper::Zero => self.boolean(true),
            Hyper::Series { cond, .. } => cond.clone(),
        };
        let old_sum = || self.sum1(f, i, a, b);
        if !inf {
            if ninf {
                let g = self.subs_(f, i, &self.neg_(i))?;
                return match self.eval_sum_hyper_from(&g, i, &self.neg_(b))? {
                    None => Ok(None),
                    Some(h) => {
                        let cond = cond_of(&h);
                        if is_false(&cond) {
                            // Piecewise((res, False), (old_sum, True))
                            return Ok(Some(old_sum()?));
                        }
                        let (r, c) = parts(&h)?;
                        Ok(Some(
                            self.piecewise_new(vec![(r, c), (old_sum()?, t)], true)?,
                        ))
                    }
                };
            }
            // `n_illegal(res) > had` counts the illegal values among the
            // tuple `(res, cond)`: only a result that is itself `oo`,
            // `-oo`, `zoo` or `nan` counts.
            let had = n_illegal(f);
            let illegal = |h: &Hyper| -> Result<bool> {
                match h {
                    Hyper::Series {
                        res,
                        f0,
                        numeric,
                        unsure,
                        ..
                    } => match res {
                        Ok(r) => Ok(had == 0 && is_illegal(r)),
                        Err(_) => {
                            let bad = had == 0 && is_illegal(f0);
                            if bad && *unsure {
                                return Err(unsupported("hyperexpand"));
                            }
                            Ok(bad && *numeric)
                        }
                    },
                    Hyper::Zero => Ok(false),
                }
            };
            let Some(r1) = self.eval_sum_hyper_from(f, i, a)? else {
                return Ok(None);
            };
            if illegal(&r1)? {
                return Ok(None);
            }
            let b1 = self.add_(vec![b.clone(), self.one()]);
            let Some(r2) = self.eval_sum_hyper_from(f, i, &b1)? else {
                return Ok(None);
            };
            if illegal(&r2)? {
                return Ok(None);
            }
            let cond = self.and_or(true, vec![cond_of(&r1), cond_of(&r2)])?;
            if is_false(&cond) {
                return Ok(None);
            }
            if [&r1, &r2].iter().any(|h| {
                matches!(
                    h,
                    Hyper::Series {
                        res: Err(Error::Unsupported(_)),
                        ..
                    }
                )
            }) {
                // Subtracting two infinite tails is only one strategy for
                // a finite sum. A missing expansion does not make the sum
                // invalid (e.g. a binomial tail with unproved termination).
                return Ok(None);
            }
            let (x1, _) = parts(&r1)?;
            let (x2, _) = parts(&r2)?;
            // `res1 - res2`: bounds take the operator.
            let diff = if crate::calculus::accumbounds::is_accum(&x1)
                || crate::calculus::accumbounds::is_accum(&x2)
            {
                self.py_sub(&x1, &x2)?
            } else {
                self.sub_(&x1, &x2)
            };
            let pair = (diff, cond);
            return Ok(Some(self.piecewise_new(vec![pair, (old_sum()?, t)], true)?));
        }
        if ninf {
            let g = self.subs_(f, i, &self.neg_(i))?;
            let r1 = self.eval_sum_hyper_from(&g, i, &self.one())?;
            let r2 = self.eval_sum_hyper_from(f, i, &self.zero())?;
            let (Some(r1), Some(r2)) = (r1, r2) else {
                return Ok(None);
            };
            let cond = self.and_or(true, vec![cond_of(&r1), cond_of(&r2)])?;
            if is_false(&cond) {
                return Ok(None);
            }
            if !is_true(&cond) && self.as_set(&cond)? == self.empty_set() {
                return Ok(None);
            }
            let (x1, _) = parts(&r1)?;
            let (x2, _) = parts(&r2)?;
            let pair = (self.add_(vec![x1, x2]), cond);
            return Ok(Some(self.piecewise_new(vec![pair, (old_sum()?, t)], true)?));
        }
        // b == oo, a != -oo
        match self.eval_sum_hyper_from(f, i, a)? {
            None => Ok(None),
            Some(Hyper::Zero) => Ok(Some(self.zero())),
            Some(h @ Hyper::Series { .. }) => {
                let Hyper::Series {
                    res,
                    cond,
                    numeric,
                    unsure,
                    series,
                    ..
                } = &h
                else {
                    unreachable!()
                };
                if is_false(cond) {
                    let is_num = match res {
                        Ok(r) => crate::assume::is_number(r),
                        Err(_) if *unsure => {
                            return Err(unsupported("hyperexpand of a divergent series"));
                        }
                        Err(_) => *numeric,
                    };
                    if is_num {
                        let d = self.dummy(
                            Some("i"),
                            &[(Fact::Integer, true), (Fact::Positive, true)],
                            None,
                        )?;
                        let g = self.subs_(f, i, &self.add_(vec![d, a.clone()]))?;
                        if facts(&g).positive() == Some(true) || facts(&g).zero() == Some(true) {
                            return Ok(Some(self.special(Special::Infinity)));
                        } else if facts(&g).negative() == Some(true) {
                            return Ok(Some(self.special(Special::NegativeInfinity)));
                        }
                    }
                    return Ok(None);
                }
                // Without a formula the value is the function itself.
                let r = match (res, series) {
                    (Err(Error::Unsupported(_)), (ap, bq, x, f0)) => {
                        let value = match super::raised_parameters::value(self, ap, bq, x)? {
                            Some(value) => value,
                            None => unexpanded(self, ap, bq, x),
                        };
                        self.mul_(vec![f0.clone(), value])
                    }
                    _ => res.clone()?,
                };
                Ok(Some(self.piecewise_new(
                    vec![(r, cond.clone()), (old_sum()?, t)],
                    true,
                )?))
            }
        }
    }
}

/// `hyper(ap, bq, z)`, not expanded.
pub(super) fn unexpanded(c: &crate::Context, ap: &[Expr], bq: &[Expr], z: &Expr) -> Expr {
    let list = |v: &[Expr]| c.tuple_(v.to_vec());
    c.func_(Func::Hyper, vec![list(ap), list(bq), z.clone()])
}

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub(crate) trait SummationsHypergeometricContextInternal {
    /// `_eval_sum_hyper(f, i, a)`: the sum from `a` to `oo` as a
    /// hypergeometric series, or `None`.
    fn eval_sum_hyper_from(&self, f: &Expr, i: &Expr, a: &Expr) -> Result<Option<Hyper>>;
    /// `hyper(ap, bq, z).convergence_statement`.
    fn hyper_convergence(&self, ap: &[Expr], bq: &[Expr], z: &Expr) -> Result<(Expr, Option<i64>)>;
}

impl SummationsHypergeometricContextInternal for crate::Context {
    fn eval_sum_hyper_from(&self, f: &Expr, i: &Expr, a: &Expr) -> Result<Option<Hyper>> {
        if !a.is_zero() {
            let g = self.subs_(f, i, &self.add_(vec![i.clone(), a.clone()]))?;
            return self.eval_sum_hyper_from(&g, i, &self.zero());
        }
        let f0 = self.subs_(f, i, &self.zero())?;
        if f0.is_zero() {
            let d = self.dummy(
                Some("i"),
                &[(Fact::Integer, true), (Fact::Positive, true)],
                None,
            )?;
            let fd = self.subs_(f, i, &d)?;
            if self
                .simplify(
                    &fd,
                    crate::build::simplify_settings::SimplifyOpts::default(),
                )?
                .is_zero()
            {
                return Ok(Some(Hyper::Zero));
            }
            let g = self.subs_(f, i, &self.add_(vec![i.clone(), self.one()]))?;
            return self.eval_sum_hyper_from(&g, i, &self.zero());
        }
        let Some(mut hs) = self.hypersimp(f, i)? else {
            return Ok(None);
        };
        if matches!(hs.as_number(), Some(Number::Float(_))) {
            hs = self.nsimplify(
                &hs,
                &crate::build::simplification_options::NsimplifyOpts::default(),
            )?;
        }
        let (numer, denom) = self.fraction(&self.factor(&hs, &[])?, false);
        let split = |e: &Expr| -> (Expr, Vec<Expr>) {
            match e.node() {
                Node::Mul(_) => {
                    let (with, without): (Vec<Expr>, Vec<Expr>) =
                        sympy_args(e).into_iter().partition(|x| has(x, i));
                    (self.raw_mul(without), with)
                }
                _ if !has(e, i) => (e.clone(), vec![]),
                _ => (self.one(), vec![e.clone()]),
            }
        };
        let (top, topl) = split(&numer);
        let (bot, botl) = split(&denom);
        let mut ab = [top, bot];
        let mut params: [Vec<Expr>; 2] = [vec![], vec![]];
        for (k, factors) in [topl, botl].into_iter().enumerate() {
            for fac in factors {
                let (base, mul) = match fac.node() {
                    Node::Pow([b, e]) => {
                        let Some(Number::Integer(m)) = e.as_number() else {
                            return Ok(None);
                        };
                        (
                            b.clone(),
                            m.to_i64().ok_or_else(|| unsupported("a huge power"))?,
                        )
                    }
                    _ => (fac.clone(), 1),
                };
                let p = self.poly_new(&base, std::slice::from_ref(i), None)?;
                if self.poly_degree(&p, 0) != Some(1) {
                    return Ok(None);
                }
                let cs = self.poly_all_coeffs(&p)?;
                let (m, n) = (&cs[0], &cs[1]);
                ab[k] = self.mul_(vec![ab[k].clone(), self.pow_(m, &self.int(mul))]);
                let q = self.div_(n, m);
                for _ in 0..mul.max(0) {
                    params[k].push(q.clone());
                }
            }
        }
        let mut ap = params[0].clone();
        ap.push(self.one());
        let x = self.div_(&ab[0], &ab[1]);
        // h = hyper(ap, bq, x): common parameters cancelled, ordered
        let (ap, bq) = self.hyper_params(&ap, &params[1]);
        let (cond, radius) = self.hyper_convergence(&ap, &bq, &x)?;
        // A hyper with Tuple arguments is never `is_number`; hyperexpand
        // leaves a divergent (radius 0) series alone, and finds closed
        // forms for 1F0 and for 2F1 at z = 1 and -1.
        let all_numbers = crate::assume::is_number(&f0)
            && crate::assume::is_number(&x)
            && ap.iter().chain(&bq).all(crate::assume::is_number);
        let pq = (ap.len(), bq.len());
        let closed = pq == (1, 0) || (pq == (2, 1) && (x.is_one() || x == self.int(-1)));
        let numeric = all_numbers && radius != Some(0) && closed;
        let unsure = all_numbers && radius != Some(0) && !closed;
        // f = combsimp(f); f.subs(i, 0)*hyperexpand(h)
        let fc = self.combsimp(f)?;
        let f0r = self.subs_(&fc, i, &self.zero())?;
        let res = match self.hyperexpand_hyper(&ap, &bq, &x) {
            // `*` with bounds is `AccumBounds.__mul__`.
            Ok(h) if crate::calculus::accumbounds::is_accum(&h) => Ok(self.py_mul(&f0r, &h)?),
            Ok(h) => Ok(self.mul_(vec![f0r.clone(), h])),
            Err(e @ Error::Unsupported(_)) => Err(e),
            Err(e) => return Err(e),
        };
        // A convergent series of finite terms has a finite value: the
        // expansion split it into divergent parts.
        if !matches!(cond.node(), Node::Special(Special::False))
            && n_illegal(f) == 0
            && res.as_ref().is_ok_and(divergent_value)
        {
            return Ok(None);
        }
        let cond = match &res {
            Ok(value) => without_gaps(self, value, &x, cond)?,
            Err(_) => cond,
        };
        Ok(Some(Hyper::Series {
            res,
            series: (ap, bq, x, f0r),
            f0,
            cond,
            numeric,
            unsure,
        }))
    }
    fn hyper_convergence(&self, ap: &[Expr], bq: &[Expr], z: &Expr) -> Result<(Expr, Option<i64>)> {
        let zero = self.zero();
        let one = self.one();
        let nonpos = |a: &Expr| self.is_le(a, &zero) == Some(true);
        let is_int = |a: &Expr| matches!(a.as_number(), Some(Number::Integer(_)));
        // radius_of_convergence: 0, oo (None) or 1
        let radius: Option<i64> = 'r: {
            if self.hyper_terminates_safely(ap, bq) {
                break 'r None;
            }
            if ap
                .iter()
                .chain(bq)
                .any(|a| facts(a).integer() == Some(true) && nonpos(a))
            {
                let mut aints: Vec<Expr> = ap
                    .iter()
                    .filter(|a| is_int(a) && nonpos(a))
                    .cloned()
                    .collect();
                let bints: Vec<Expr> = bq
                    .iter()
                    .filter(|a| is_int(a) && nonpos(a))
                    .cloned()
                    .collect();
                if aints.len() < bints.len() {
                    break 'r Some(0);
                }
                let mut popped = false;
                for b in &bints {
                    let mut cancelled = false;
                    while let Some(a) = aints.pop() {
                        if self.is_ge(&a, b) == Some(true) {
                            cancelled = true;
                            break;
                        }
                        popped = true;
                    }
                    if !cancelled {
                        break 'r Some(0);
                    }
                }
                if !aints.is_empty() || popped {
                    break 'r None;
                }
            }
            if ap.len() == bq.len() + 1 {
                Some(1)
            } else if ap.len() <= bq.len() {
                None
            } else {
                Some(0)
            }
        };
        match radius {
            Some(0) => return Ok((self.boolean(false), radius)),
            None => return Ok((self.boolean(true), radius)),
            _ => {}
        }
        let mut eta = self.zero();
        for a in ap {
            eta = self.add_(vec![eta, a.clone()]);
        }
        for b in bq {
            eta = self.sub_(&eta, b);
        }
        let re = self.func_(Func::Re, vec![eta]);
        // `abs(z)`: bounds are their own `__abs__`.
        let absz = if crate::calculus::accumbounds::is_accum(z) {
            self.accum_abs(z)?
        } else {
            self.func_(Func::Abs, vec![z.clone()])
        };
        let rel = |k: Compound, l: &Expr, r: &Expr| self.relational(k, l, r);
        let c1 = self.and_or(
            true,
            vec![
                rel(Compound::StrictLessThan, &re, &zero)?,
                rel(Compound::LessThan, &absz, &one)?,
            ],
        )?;
        let c2 = self.and_or(
            true,
            vec![
                rel(Compound::GreaterThan, &re, &zero)?,
                rel(Compound::StrictLessThan, &re, &one)?,
                rel(Compound::LessThan, &absz, &one)?,
                rel(Compound::Unequality, z, &one)?,
            ],
        )?;
        let c3 = self.and_or(
            true,
            vec![
                rel(Compound::GreaterThan, &re, &one)?,
                rel(Compound::StrictLessThan, &absz, &one)?,
            ],
        )?;
        Ok((self.and_or(false, vec![c1, c2, c3])?, radius))
    }
}

/// `cond` without the arguments 0 and 1 of the series if its closed form is
/// not defined there: `-log(1 - x)/x` is the sum of `x**k/(k + 1)`, but not at
/// `x = 0`. Such a form has no other gaps where the series converges.
fn without_gaps(c: &crate::Context, value: &Expr, z: &Expr, cond: Expr) -> Result<Expr> {
    let mut conditions = vec![cond];
    for point in [c.zero(), c.one()] {
        let equation = c.sub_(z, &point);
        for v in c.free_symbols(z) {
            let Ok(solutions) = c.solveset_real(&equation, &v) else {
                continue;
            };
            if crate::set_node::set_kind(&solutions) != Some(Compound::FiniteSet) {
                continue;
            }
            let gap = c.elements(&solutions).iter().any(|s| {
                let excluded = c
                    .subs_(&conditions[0], &v, s)
                    .is_ok_and(|e| matches!(e.node(), Node::Special(Special::False)));
                !excluded && c.subs_(value, &v, s).is_ok_and(|e| divergent_value(&e))
            });
            if gap {
                conditions.push(c.relational(Compound::Unequality, z, &point)?);
                break;
            }
        }
    }
    c.and_or(true, conditions)
}
