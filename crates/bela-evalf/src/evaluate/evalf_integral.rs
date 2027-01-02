//! `evalf_integral` and `do_integral` (`sympy/core/evalf.py`): a definite
//! integral evaluated numerically by tanh-sinh quadrature, the working
//! precision raised until the result is accurate enough.
//!
//! Ported from SymPy 1.14, Copyright (c) SymPy Development Team,
//! BSD-3-Clause.

use bela_mp::quadrature::{QVal, quadts};

use super::*;
use kernel::integration::{Singular, singular_points};
use kernel::number::Float;

#[path = "evalf_integral/oscillatory_tail.rs"]
mod oscillatory_tail;

#[path = "evalf_integral/steps.rs"]
mod steps;

type FiniteValue = (Option<Mpf>, Option<Mpf>);

impl Evaluator<'_> {
    /// `evalf_integral(expr, prec, options)`.
    pub(super) fn evalf_integral(self, expr: &Expr, prec: i64, o: &mut Opts) -> R {
        // The integrals beside its singular points count for the whole.
        let pending = kernel::build::deferred_error_pending();
        let _values = bela_mp::gammazeta::ZetaValues::new();
        if let Some((result, _)) =
            bela_par::work::limited(MOST_WORK, || self.integral(expr, prec, o))
        {
            return result;
        }
        // What was cut short has no value; only the user's own stop is one.
        if !pending
            && let Some(error @ (kernel::Error::Foreign(_) | kernel::Error::Memory)) =
                kernel::build::take_deferred_error()
        {
            kernel::build::defer_error(error);
        }
        Err(Fail::NotImpl)
    }

    fn integral(self, expr: &Expr, prec: i64, o: &mut Opts) -> R {
        let limits = &expr.args()[1..];
        if limits.len() != 1 || limits[0].args().len() != 3 {
            return Err(Fail::NotImpl);
        }
        let distribution = |e: &Expr| {
            kernel::traverse::has_where(e, |a| {
                matches!(a.node(), Node::Func(kernel::expr::Func::DiracDelta, _))
            })
        };
        if distribution(&expr.args()[0]) {
            // Pointwise samples miss the entire mass of a distribution.
            // Only proceed once symbolic integration has eliminated it.
            let exact = match &o.subs {
                Some(subs) => self.subs_all(expr, subs),
                None => expr.clone(),
            };
            let area = self
                .quietly(|| self.doit(&exact).ok())
                .ok_or(Fail::NotImpl)?;
            if area == exact
                || distribution(&area)
                || kernel::traverse::has_where(&area, |a| {
                    matches!(
                        a.node(),
                        Node::Compound(
                            kernel::expr::Compound::Integral
                                | kernel::expr::Compound::NonElementaryIntegral,
                            _
                        )
                    )
                })
            {
                return Err(Fail::NotImpl);
            }
            return self.evalf_(&area, prec, o);
        }
        if o.quad_osc
            && prec <= 256
            && o.subs.as_ref().is_none_or(|subs| subs.is_empty())
            && let Some(area) = self.elementary_osc_tail(
                &expr.args()[0],
                &limits[0].args()[0],
                &limits[0].args()[1],
                &limits[0].args()[2],
            )
            && let Ok(result) = self.evalf_(&area, prec, o)
        {
            return Ok(result);
        }
        if !o.quad_osc
            && o.subs.as_ref().is_none_or(|subs| subs.is_empty())
            && let Some(area) = self.step_integral(expr)
        {
            return self.evalf_(&area, prec, o);
        }
        // `quadosc` has its own way with an infinite range.
        let mut converges = o.quad_osc || o.converges;
        if !converges {
            let [x, a, b] = limits[0].args() else {
                return Err(Fail::NotImpl);
            };
            let nothing = || Singular::Points(vec![], false);
            let found = self.quietly(|| Some(singular_points(self.0, &expr.args()[0], x, [a, b])));
            match found.unwrap_or_else(nothing) {
                Singular::Divergent => return Err(Fail::NotImpl),
                Singular::Points(points, known) => {
                    converges = known;
                    if !points.is_empty()
                        && let Some(area) = self.quietly(|| self.beside_points(expr, &points))
                    {
                        let outer = std::mem::replace(&mut o.converges, known);
                        let area = self.evalf_(&area, prec, o);
                        o.converges = outer;
                        let area = area?;
                        // The parts can cancel down to no digit at all.
                        return match agreed(&area, &area) {
                            Some(_) => Ok(area),
                            None => Err(Fail::NotImpl),
                        };
                    }
                }
            }
        }
        if !o.quad_osc
            && let Some(area) = self.visible_peak_integral(expr)
        {
            return self.evalf_(&area, prec, o);
        }
        let near = self.integral_from_its_start(expr, o);
        let expr = near.as_ref().unwrap_or(expr);
        let mut workprec = prec;
        let mut i = 0u32;
        let most = prec.saturating_mul(MOST_PRECISION).max(1 << 12);
        let maxprec = o.maxprec.unwrap_or(INF).min(most);
        let mut previous: Option<(i64, i64)> = None;
        let mut before: Option<Res> = None;
        let mut samples = None;
        loop {
            let result = self.do_integral(expr, workprec, o, &mut samples)?;
            let accuracy = complex_accuracy(&result);
            let done = accuracy >= prec;
            if done && (converges || i == 0) {
                return Ok(result);
            }
            if done || workprec >= maxprec {
                // Without a sure error estimate, or if the integral may
                // diverge, two passes have to agree.
                match agreed(before.as_ref().unwrap_or(&result), &result) {
                    Some(result) if before.is_some() || converges => return Ok(result),
                    _ if workprec >= maxprec => return Err(Fail::NotImpl),
                    _ => {}
                }
            }
            before = Some(result);
            if done {
                workprec = workprec.saturating_add(prec);
            } else if accuracy == -1 {
                workprec *= 2;
            } else {
                let missing = prec.saturating_sub(accuracy).saturating_add(10);
                let mut step = prec.max(1i64 << i.min(62)).max(missing);
                // At a singular end each working bit adds only a fraction of
                // a bit of accuracy (a tenth for x**(-9/10)). When the last
                // two passes show that, go where it leads instead of paying
                // for the passes between, but at most to four times the
                // precision: two passes are a rough guide.
                if let Some((lower, less)) = previous
                    && accuracy > less
                {
                    let needed = missing.saturating_mul(workprec - lower) / (accuracy - less);
                    step = step.max(needed.min(workprec.saturating_mul(3)));
                }
                previous = Some((workprec, accuracy));
                workprec = workprec.saturating_add(step);
            }
            workprec = workprec.min(maxprec);
            i += 1;
        }
    }

    /// The integral `expr` as a sum of integrals from the `points` inside its
    /// range, over the distance from each: a quadrature needs a singular
    /// point at an end, and all digits of the distance to it.
    fn beside_points(self, expr: &Expr, points: &[Expr]) -> Option<Expr> {
        let f = &expr.args()[0];
        let [x, a, b] = expr.args()[1].args() else {
            return None;
        };
        let backward = self.is_lt(b, a) == Some(true);
        let (lo, hi) = if backward { (b, a) } else { (a, b) };
        let infinite = |e: &Expr| {
            matches!(
                e.node(),
                Node::Special(Special::Infinity | Special::NegativeInfinity)
            )
        };
        let size = |e: &Expr| kernel::traverse::post_order(std::slice::from_ref(e)).len();
        let t = self
            .dummy(None, &[(kernel::assume::Fact::Positive, true)], None)
            .ok()?;
        let mut parts = vec![];
        let mut part = |f: &Expr, x: &Expr, a: &Expr, b: &Expr| {
            let limits = [(x.clone(), a.clone(), b.clone())];
            let part = self.limits_from(kernel::expr::Compound::Integral, f, &limits);
            parts.push(part.ok()?);
            Some(())
        };
        let mut from = lo.clone();
        for (k, p) in points.iter().enumerate() {
            let (first, last) = (k == 0, k + 1 == points.len());
            // To the left up to the middle between two points, to the right
            // up to the middle or the end.
            let left = if first && infinite(lo) {
                part(f, x, lo, &self.sub_(p, &self.one()))?;
                self.one()
            } else {
                self.sub_(p, &from)
            };
            let to = if last {
                hi.clone()
            } else {
                self.div_(&self.add2_(p, &points[k + 1]), &self.int(2))
            };
            let right = if infinite(&to) {
                part(f, x, &self.add2_(p, &self.one()), hi)?;
                self.one()
            } else {
                self.sub_(&to, p)
            };
            for (width, at) in [(left, self.sub_(p, &t)), (right, self.add2_(p, &t))] {
                let moved = self.subs_(f, x, &at).ok()?;
                // `(1 + t)**2 - 1` cancels.
                let expanded = self.expand(&moved).ok()?;
                let shorter = size(&expanded) <= size(&moved);
                part(
                    if shorter { &expanded } else { &moved },
                    &t,
                    &self.zero(),
                    &width,
                )?;
            }
            from = to;
        }
        let sum = self.add_(parts);
        Some(if backward { self.neg_(&sum) } else { sum })
    }

    /// An integral over a short interval far from 0, like that of
    /// `1/sqrt(x - 10**6)` from `10**6` to `10**6 + 1`, over the distance
    /// from its lower limit: a rounded `x` has too few bits left to tell how
    /// far it is from the singular end.
    fn integral_from_its_start(self, expr: &Expr, o: &mut Opts) -> Option<Expr> {
        const FAR: i64 = 6;
        let limits = expr.args()[1].args();
        let (x, a, b) = (&limits[0], &limits[1], &limits[2]);
        if a.is_zero() || !is_number(a) || !is_number(b) || o.quad_osc {
            return None;
        }
        self.quietly(|| {
            let at = |end: &Expr| match self.to_mpmath(end, 53, true)? {
                MpNum::R(end) if !is_inf_nan(&end) => Some(end),
                _ => None,
            };
            let (low, high) = (at(a)?, at(b)?);
            let length = fastlog(Some(&mp::mpf_sub(&high, &low, 53, FAST)));
            if fastlog(Some(&low)) - length < FAR {
                return None;
            }
            let moved = self.add_(vec![a.clone(), x.clone()]);
            let func = self.subs_(&expr.args()[0], x, &moved).ok()?;
            self.limits_from(
                kernel::expr::Compound::Integral,
                &func,
                &[(x.clone(), self.zero(), self.sub_(b, a))],
            )
            .ok()
        })
    }

    /// `as_mpmath(x, prec, options)` for a real limit.
    fn integral_limit(self, x: &Expr, prec: i64, o: &mut Opts) -> Result<Mpf, Fail> {
        match x.node() {
            Node::Special(Special::Infinity) => return Ok(Mpf::inf()),
            Node::Special(Special::NegativeInfinity) => return Ok(Mpf::ninf()),
            _ => {}
        }
        match self.evalf_(x, prec, o)? {
            Res::Val(q) if q.im.is_none() => Ok(q.re.unwrap_or_else(Mpf::zero)),
            _ => Err(Fail::NotImpl),
        }
    }

    /// `as_mpmath(2*pi/A, prec)` for the `A` of `func.match(cos(A*x +
    /// B)*D)` (or of `sin`), as `do_integral` finds it for `quad='osc'`.
    fn oscillation_period(
        self,
        func: &Expr,
        x: &Expr,
        prec: i64,
        o: &mut Opts,
    ) -> Result<Mpf, Fail> {
        let wild = |name: &str, exclude: Vec<Expr>| {
            self.wild(name, &[], exclude, vec![])
                .map_err(|e| Fail::Err(EvalfError::Unsupported(e.to_string())))
        };
        let a = wild("A", vec![x.clone()])?;
        let b = wild("B", vec![x.clone()])?;
        let d = wild("D", vec![])?;
        let arg = self.add_(vec![self.mul_(vec![a.clone(), x.clone()]), b]);
        let mut m = None;
        for f in [Func::Cos, Func::Sin] {
            let pattern = self.mul_(vec![self.func_(f, vec![arg.clone()]), d.clone()]);
            let r = self
                .pattern_match(func, &pattern, false)
                .map_err(|e| Fail::Err(EvalfError::Unsupported(e.to_string())))?;
            if let Some(r) = r.filter(|r| !r.0.is_empty()) {
                m = Some(r);
                break;
            }
        }
        let Some(m) = m else {
            return Err(Fail::Err(EvalfError::Value(
                "An integrand of the form sin(A*x+B)*f(x) or cos(A*x+B)*f(x) is required \
                 for oscillatory quadrature"
                    .into(),
            )));
        };
        let av =
            m.0.iter()
                .find(|(k, _)| *k == a)
                .map(|(_, v)| v.clone())
                .ok_or(Fail::NotImpl)?;
        let period = self.div_(
            &self.mul_(vec![self.int(2), self.special(Special::Pi)]),
            &av,
        );
        self.integral_limit(&period, prec, o)
    }

    /// The value of an integrand at a point; `None` if it is infinite or
    /// undefined there.
    fn finite_value(
        self,
        func: &Expr,
        prec: i64,
        o: &mut Opts,
    ) -> Result<Option<FiniteValue>, Fail> {
        let pending = kernel::build::deferred_error_pending();
        let value = self.evalf_(func, prec, o);
        if !pending {
            match kernel::build::take_deferred_error() {
                None => {}
                Some(kernel::Error::ZeroDivision(_) | kernel::Error::InvalidArgument(_)) => {
                    return Ok(None);
                }
                Some(error) => kernel::build::defer_error(error),
            }
        }
        Ok(match value {
            Ok(Res::Val(q)) => {
                let finite = |m: &Option<Mpf>| m.as_ref().is_none_or(|m| !is_inf_nan(m));
                (finite(&q.re) && finite(&q.im)).then_some((q.re, q.im))
            }
            Ok(Res::Zoo) | Err(Fail::Err(EvalfError::Value(_))) => None,
            Err(error) => return Err(error),
        })
    }

    /// `do_integral(expr, prec, options)`. `samples` keeps what
    /// [`resolve_narrow_features`] needs from one working precision to the
    /// next.
    fn do_integral(self, expr: &Expr, prec: i64, o: &mut Opts, samples: &mut Option<Samples>) -> R {
        let pending = kernel::build::deferred_error_pending();
        let func = expr.args()[0].clone();
        let l = expr.args()[1].args();
        let (x, mut xlow, mut xhigh) = (l[0].clone(), l[1].clone(), l[2].clone());
        if xlow == xhigh {
            xlow = self.zero();
            xhigh = self.zero();
        } else if !self.free_symbols(&func).contains(&x) {
            let (fl, fh) = (self.free_symbols(&xlow), self.free_symbols(&xhigh));
            if !fl.is_disjoint(&fh) {
                let diff = self.sub_(&xhigh, &xlow);
                if is_number(&diff) {
                    xlow = self.zero();
                    xhigh = diff;
                }
            }
        }
        let oldmaxprec = o.maxprec;
        o.maxprec = Some(o.maxprec().min(2 * prec));
        let a = self.integral_limit(&xlow, prec + 15, o);
        let b = self.integral_limit(&xhigh, prec + 15, o);
        let (a, b) = match (a, b) {
            (Ok(a), Ok(b)) => (a, b),
            (Err(e), _) | (_, Err(e)) => {
                o.maxprec = oldmaxprec;
                return Err(e);
            }
        };
        // Unequal numbers that agree to this precision are no empty interval:
        // ask for more digits, as for a result of unknown size.
        let number = |e: &Expr| matches!(e.node(), Node::Number(_));
        if mp::mpf_eq(&a, &b) && xlow != xhigh && number(&xlow) && number(&xhigh) {
            o.maxprec = oldmaxprec;
            return Ok(val(Some(mp::mpf_shift(&Mpf::one(), -prec)), None, -1, 0));
        }
        // quad='osc': the period of the integrand sin(A*x + B)*f(x) or
        // cos(A*x + B)*f(x)
        let period = if o.quad_osc {
            match self.oscillation_period(&func, &x, prec + 15, o) {
                Ok(p) => Some(p),
                Err(e) => {
                    o.maxprec = oldmaxprec;
                    return Err(e);
                }
            }
        } else {
            None
        };
        let seen = std::cell::RefCell::new(Seen::default());
        // mpmath's exponents are unbounded, bela's are i64: where the
        // integrand grows or decays exponentially, nodes past 2**40 (in the
        // tails of an infinite interval) would overflow them, so they count
        // as zero there; their weighted values are far below the tolerance.
        // A short interval far from the origin has no such tails.
        let long = [&a, &b].iter().any(|end| end.is_inf() || end.is_ninf())
            || fastlog(Some(&mp::mpf_sub(&b, &a, 53, FAST))) > 40;
        let exponential = long
            && kernel::traverse::post_order(std::slice::from_ref(&func))
                .iter()
                .any(|n| match n.node() {
                    Node::Func(
                        Func::Exp
                        | Func::Sinh
                        | Func::Cosh
                        | Func::Tanh
                        | Func::Coth
                        | Func::Sech
                        | Func::Csch,
                        a,
                    ) => self.free_symbols(&a[0]).contains(&x),
                    Node::Pow([_, e]) => self.free_symbols(e).contains(&x),
                    _ => false,
                });
        // The expression's arithmetic eligibility is structural, not a
        // property of a quadrature point. Retain that analysis and reuse the
        // scratch allocations, but discard every numerical value whenever
        // the substitution changes (including precision-history values).
        let mut inner = Opts {
            subs: Some(std::rc::Rc::new(vec![(x.clone(), self.zero())])),
            integrand: true,
            ..Opts::default()
        };
        // Whether the integrand was seen to vanish at the first such node.
        let mut decays = false;
        let mut f = |t: &Mpf, p: i64| -> Result<QVal, Fail> {
            let far = exponential && !t.man.is_zero() && t.exp.clone() + t.bc > 40;
            if far && std::mem::replace(&mut decays, true) {
                seen.borrow_mut().have[0] = true;
                return Ok((Mpf::zero(), None));
            }
            let tv = match Float::from_mpf(t.clone(), p) {
                Some(f) => self.number(Number::Float(f)),
                None => self.zero(),
            };
            inner.maxprec = None;
            inner.fallback = false;
            inner.cache.clear();
            inner.arithmetic.clear();
            std::rc::Rc::make_mut(inner.subs.as_mut().unwrap())[0].1 = tv;
            if far {
                // Exponentially small, or the integral diverges.
                let mut evaluate = || match self.evalf_(&func, p, &mut inner) {
                    Ok(Res::Val(q)) => Some(fastlog(q.re.as_ref()).max(fastlog(q.im.as_ref()))),
                    _ => None,
                };
                let vanishes = match self.quietly(&mut evaluate) {
                    Some(size) => size <= -p,
                    // Out of range, like `exp(-exp(10**14))`.
                    None => {
                        let end = if mp::mpf_gt(&Mpf::zero(), t) {
                            self.neg_oo()
                        } else {
                            self.oo()
                        };
                        let limit = self.quietly(|| self.limit(&func, &x, &end, "-").ok());
                        limit.is_some_and(|limit| limit.is_zero())
                    }
                };
                if !vanishes {
                    return Err(Fail::NotImpl);
                }
                seen.borrow_mut().have[0] = true;
                return Ok((Mpf::zero(), None));
            }
            bela_par::work::charge(SAMPLE_WORK);
            if bela_par::work::stop() {
                return Err(Fail::NotImpl);
            }
            // Beside a singular point, the argument of a function may need
            // the digits of the distance to it: `1 + t` in `li(1 + t)`.
            let mut value = self.finite_value(&func, p, &mut inner)?;
            let distance = fastlog(Some(t)).to_i64().map_or(0, |size| -size);
            if value.is_none() && (1..=MOST_DISTANCE).contains(&distance) {
                inner.cache.clear();
                inner.arithmetic.clear();
                value = self.finite_value(&func, p.saturating_add(distance), &mut inner)?;
            }
            // An infinite value is none of the integral's.
            let (re, im) = value.ok_or(Fail::NotImpl)?;
            // Neither is one like `exp(10**100)`: the integral diverges, or
            // the next samples are larger still.
            let size = fastlog(re.as_ref()).max(fastlog(im.as_ref()));
            if size > LARGEST {
                return Err(Fail::NotImpl);
            }
            seen.borrow_mut().add(&Seen {
                have: [re.is_some(), im.is_some()],
                max: [fastlog(re.as_ref()), fastlog(im.as_ref())],
            });
            let re = re.unwrap_or_else(Mpf::zero);
            Ok((re, im))
        };
        let r = match period {
            // quadosc does not do error detection yet
            Some(period) => {
                super::quadosc::quadosc(&mut f, &a, &b, &period, prec + 5).and_then(|v| {
                    v.map(|v| ((v, None), bela_mp::exponent::Exponent::from(MINUS_INF)))
                        .ok_or_else(|| {
                            Fail::Err(EvalfError::Value(
                                "quadosc requires an infinite integration interval".into(),
                            ))
                        })
                })
            }
            None => (|| -> Result<_, Fail> {
                let mut spread = Spread::of(&a, &b);
                let (v, e) = quadts::<Fail>(
                    &mut |x: &Mpf, wp: i64| {
                        let value = f(x, wp)?;
                        spread.see(x, &value);
                        Ok(value)
                    },
                    &a,
                    &b,
                    prec + 5,
                )?;
                let (v, e) = if spread.is_wide() {
                    let samples = match samples {
                        Some(samples) if samples.cover(&a, &b) => samples,
                        samples => {
                            let nodes = seen.take();
                            let grid = Grid::sample(&mut f, &a, &b)?;
                            samples.insert(Samples {
                                over: (a.clone(), b.clone()),
                                seen: seen.replace(nodes),
                                grid,
                            })
                        }
                    };
                    seen.borrow_mut().add(&samples.seen);
                    match &samples.grid {
                        Some(grid) => {
                            resolve_narrow_features(&mut f, grid, &a, &b, prec + 5, v, e)?
                        }
                        None => (v, e),
                    }
                } else {
                    (v, e)
                };
                Ok((v, fastlog(Some(&e))))
            })(),
        };
        o.maxprec = oldmaxprec;
        if !pending {
            match kernel::build::take_deferred_error() {
                None => {}
                // A pole at a sample point: the integral keeps its form.
                Some(kernel::Error::ZeroDivision(_)) => return Err(Fail::NotImpl),
                Some(error) => kernel::build::defer_error(error),
            }
        }
        let ((rre, rim), quadrature_error) = r?;
        let part = |have: bool,
                    v: Option<Mpf>,
                    max_term: bela_mp::exponent::Exponent|
         -> (Option<Mpf>, i64) {
            if !have {
                return (None, 0);
            }
            let v = v.unwrap_or_else(Mpf::zero);
            if v.is_zero() {
                // scaled_zero: a power of two of the error's magnitude,
                // with accuracy -1.
                let mag = -(bela_mp::exponent::Exponent::from(prec)
                    .max(max_term)
                    .max(quadrature_error.clone()));
                return (Some(mp::mpf_shift(&Mpf::one(), mag)), -1);
            }
            // The quadrature's error is absolute; an accuracy is relative to
            // the value (2**(mag - 1) <= |v|), which SymPy forgets: it
            // claims 15 digits of exp(-200 - x) over [0, 1] with 11 right.
            let mag = fastlog(Some(&v));
            let acc = -((max_term - mag.clone() - prec).max(quadrature_error.clone() - mag + 1));
            (Some(v), super::accuracy_bound(&acc))
        };
        let Seen {
            have: [have_re, have_im],
            max: [max_re, max_im],
        } = seen.into_inner();
        let (re, re_acc) = part(have_re, Some(rre), max_re);
        let (im, im_acc) = part(have_im, rim, max_im);
        Ok(val(re, im, re_acc, im_acc))
    }
}

/// `last` with the digits that it shares with the pass `before`; `None` if
/// there are none.
fn agreed(before: &Res, last: &Res) -> Option<Res> {
    let (Res::Val(p), Res::Val(q)) = (before, last) else {
        return None;
    };
    let zero = Mpf::zero();
    let parts = |q: &Quad| {
        let part = |m: &Option<Mpf>| m.clone().unwrap_or_else(|| zero.clone());
        [part(&q.re), part(&q.im)]
    };
    let ([p_re, p_im], [q_re, q_im]) = (parts(p), parts(q));
    let gap = |p: &Mpf, q: &Mpf| fastlog(Some(&mp::mpf_sub(p, q, 53, FAST)));
    let gap = gap(&p_re, &q_re).max(gap(&p_im, &q_im));
    let size = fastlog(Some(&q_re)).max(fastlog(Some(&q_im)));
    // A vanishing integral has no digits: its values shrink with the
    // precision, or are tiny in both passes.
    let earlier = fastlog(Some(&p_re)).max(fastlog(Some(&p_im)));
    let below = |bound: i64| {
        let bound = bela_mp::exponent::Exponent::from(-bound);
        size < bound && earlier < bound
    };
    let shrinks = size < earlier || (p_re == q_re && p_im == q_im);
    let vanishes = below(TINY) || below(SMALL) && shrinks;
    let accuracy = complex_accuracy(last);
    let shared = accuracy_bound(&(size - gap));
    if vanishes && accuracy < SHARED {
        return Some(last.clone());
    }
    if shared.min(accuracy) < SHARED {
        return None;
    }
    let mut q = q.clone();
    q.re_acc = q.re_acc.min(shared);
    q.im_acc = q.im_acc.min(shared);
    Some(Res::Val(q))
}

/// The work for one integral. When it is used up, the integral stays.
const MOST_WORK: u64 = 4_000_000;
/// The work of one sample beside what its evaluation counts.
const SAMPLE_WORK: usize = 8;
/// The working precision grows to at most this many times the asked one.
const MOST_PRECISION: i64 = 64;
/// The most digits (bits) added for a sample beside a singular point.
const MOST_DISTANCE: i64 = 1 << 14;
/// log2 of the largest sample that a quadrature adds up.
const LARGEST: i64 = 1 << 32;

/// Values below `2**-SMALL` that shrink, and all below `2**-TINY`, count as
/// zero.
const SMALL: i64 = 30;
const TINY: i64 = 1000;
/// The least bits of a value that doesn't vanish.
const SHARED: i64 = 5;

/// Which parts (real, imaginary) the integrand's values had, and the largest
/// magnitude (`fastlog`) of each.
struct Seen {
    have: [bool; 2],
    max: [bela_mp::exponent::Exponent; 2],
}

impl Default for Seen {
    fn default() -> Self {
        Self {
            have: [false; 2],
            max: [MINUS_INF, MINUS_INF].map(bela_mp::exponent::Exponent::from),
        }
    }
}

impl Seen {
    fn add(&mut self, other: &Self) {
        for k in 0..2 {
            self.have[k] |= other.have[k];
            if other.max[k] > self.max[k] {
                self.max[k] = other.max[k].clone();
            }
        }
    }
}

/// The precision that tells points of the finite interval from `a` to `b`
/// apart to 53 bits of its length: far from the origin, the points of a short
/// interval agree in their leading digits.
fn position_precision(a: &Mpf, b: &Mpf) -> i64 {
    let size = |m: &Mpf| fastlog(Some(m));
    let common = size(a).max(size(b)) - size(&mp::mpf_sub(b, a, 53, FAST));
    // Equal ends have no length, and nothing to tell apart.
    let common = common.to_i64().filter(|_| !mp::mpf_eq(a, b));
    53i64.saturating_add(common.unwrap_or(0).max(0))
}

/// The magnitudes a quadrature met at its nodes inside a finite interval,
/// away from the ends (where integrable singularities live). A peak too
/// narrow for the nodes shows as an integrand that varies by orders of
/// magnitude between them; one of a steady size needs no second look.
struct Spread {
    inside: Option<(Mpf, Mpf)>,
    range: Option<(bela_mp::exponent::Exponent, bela_mp::exponent::Exponent)>,
    zero: bool,
}

impl Spread {
    /// log2 of the ratio between magnitudes that counts as wide.
    const WIDE: i64 = 12;

    fn of(a: &Mpf, b: &Mpf) -> Self {
        let finite = |m: &Mpf| !(m.is_inf() || m.is_ninf() || m.is_nan());
        let inside = (finite(a) && finite(b)).then(|| {
            let (a, b) = if mp::mpf_gt(a, b) { (b, a) } else { (a, b) };
            let wp = position_precision(a, b);
            let margin = mp::mpf_shift(&mp::mpf_sub(b, a, wp, FAST), -4);
            (
                mp::mpf_add(a, &margin, wp, FAST),
                mp::mpf_sub(b, &margin, wp, FAST),
            )
        });
        Self {
            inside,
            range: None,
            zero: false,
        }
    }

    fn see(&mut self, x: &Mpf, value: &QVal) {
        let Some((lo, hi)) = &self.inside else {
            return;
        };
        if mp::mpf_gt(lo, x) || mp::mpf_gt(x, hi) {
            return;
        }
        let size = [Some(&value.0), value.1.as_ref()]
            .into_iter()
            .flatten()
            .filter(|m| !m.is_zero())
            .map(|m| fastlog(Some(m)))
            .max();
        let Some(size) = size else {
            self.zero = true;
            return;
        };
        self.range = Some(match self.range.take() {
            None => (size.clone(), size),
            Some((low, high)) => (low.min(size.clone()), high.max(size)),
        });
    }

    fn is_wide(&self) -> bool {
        self.inside.is_some()
            && (self.zero
                || self
                    .range
                    .as_ref()
                    .is_none_or(|(low, high)| high.clone() - low.clone() > Self::WIDE))
    }
}

/// log2 of the grid pieces of [`resolve_narrow_features`].
const RESOLUTION_GRID_LOG2: i64 = 7;

/// The [`Grid`] of an integral and the ends it was sampled between.
struct Samples {
    over: (Mpf, Mpf),
    seen: Seen,
    /// None when a sample failed to evaluate.
    grid: Option<Grid>,
}

impl Samples {
    /// Whether the grid serves the interval from `a` to `b` too: the ends are
    /// the same up to a small part of its length (a higher working precision
    /// gives more of their digits).
    fn cover(&self, a: &Mpf, b: &Mpf) -> bool {
        let gap = |x: &Mpf, y: &Mpf| mp::mpf_abs(&mp::mpf_sub(x, y, 53, FAST), 53, FAST);
        let slack = mp::mpf_shift(&gap(a, b), -RESOLUTION_GRID_LOG2 - 10);
        !mp::mpf_gt(&gap(a, &self.over.0), &slack) && !mp::mpf_gt(&gap(b, &self.over.1), &slack)
    }
}

/// The integrand on the interior points of a uniform grid over a finite
/// interval. The comparison it serves needs magnitudes, not digits, so one
/// grid does for every working precision.
struct Grid {
    sum_re: Mpf,
    sum_im: Mpf,
    /// The sum of the samples' absolute values.
    mass: Mpf,
    /// The largest sample and its index.
    peak: Mpf,
    peak_at: i64,
}

impl Grid {
    /// The precision of the sums.
    const PREC: i64 = 53;

    /// `i/2**RESOLUTION_GRID_LOG2` of the way from `a` to `b`.
    fn point(a: &Mpf, b: &Mpf, i: i64, wp: i64) -> Mpf {
        let step = mp::mpf_shift(&mp::mpf_sub(b, a, wp, FAST), -RESOLUTION_GRID_LOG2);
        let offset = mp::mpf_mul_int(&step, &Int::from(i), wp, FAST);
        mp::mpf_add(a, &offset, wp, FAST)
    }

    /// None when the interval is not finite or a sample fails to evaluate.
    fn sample(
        f: &mut dyn FnMut(&Mpf, i64) -> Result<QVal, Fail>,
        a: &Mpf,
        b: &Mpf,
    ) -> Result<Option<Self>, Fail> {
        let finite = |m: &Mpf| !(m.is_inf() || m.is_ninf() || m.is_nan());
        if !finite(a) || !finite(b) || mp::mpf_eq(a, b) {
            return Ok(None);
        }
        let lp = Self::PREC;
        let wp = position_precision(a, b);
        let mut grid = Self {
            sum_re: Mpf::zero(),
            sum_im: Mpf::zero(),
            mass: Mpf::zero(),
            peak: Mpf::zero(),
            peak_at: 0,
        };
        for i in 1..1i64 << RESOLUTION_GRID_LOG2 {
            poll_interrupt()?;
            let Ok((re, im)) = f(&Self::point(a, b, i, wp), wp) else {
                return Ok(None);
            };
            let im = im.unwrap_or_else(Mpf::zero);
            let size = mp::mpf_add(
                &mp::mpf_abs(&re, lp, FAST),
                &mp::mpf_abs(&im, lp, FAST),
                lp,
                FAST,
            );
            grid.mass = mp::mpf_add(&grid.mass, &size, lp, FAST);
            grid.sum_re = mp::mpf_add(&grid.sum_re, &re, lp, FAST);
            grid.sum_im = mp::mpf_add(&grid.sum_im, &im, lp, FAST);
            if mp::mpf_gt(&size, &grid.peak) {
                (grid.peak, grid.peak_at) = (size, i);
            }
        }
        Ok(Some(grid))
    }
}

/// A fixed-node quadrature steps over a feature narrower than its node
/// spacing: `exp(-10**6*(x - 1/3)**2)` on [0, 1] gave 1.7e-210 for
/// 1.8e-3, with a tiny error estimate because both degrees missed the
/// peak. On a finite interval, `grid` has the integrand on the interior
/// points of `2**RESOLUTION_GRID_LOG2` pieces. When the grid's
/// rectangle sum differs from the result by more than a quarter of the
/// absolute mass the grid sees (`sum |f(x_i)| h`), the quadrature missed
/// part of the integrand, so integrate the pieces separately and sum them.
/// Cancellation (an oscillation over whole periods) agrees with the grid
/// and costs nothing more. A result larger than the mass the grid sees (a
/// steep endpoint singularity) stands: nothing was stepped over, and the
/// quadrature's own error estimate covers it. A sample that fails to evaluate (an
/// interior singularity, say) leaves the result as it is. This narrows the
/// blind spot without closing it: a feature narrower than the grid spacing
/// can still hide between samples (the certified Taylor-model quadrature
/// of bela-ball-eval has none).
fn resolve_narrow_features(
    f: &mut dyn FnMut(&Mpf, i64) -> Result<QVal, Fail>,
    grid: &Grid,
    a: &Mpf,
    b: &Mpf,
    prec: i64,
    v: QVal,
    e: Mpf,
) -> Result<(QVal, Mpf), Fail> {
    let Grid {
        sum_re,
        sum_im,
        mass,
        peak,
        peak_at,
        ..
    } = grid;
    let peak_at = *peak_at;
    let n = 1i64 << RESOLUTION_GRID_LOG2;
    let wp = prec + 10;
    let step = mp::mpf_shift(&mp::mpf_sub(b, a, wp, FAST), -RESOLUTION_GRID_LOG2);
    let point = |i: i64| Grid::point(a, b, i, wp);
    let lp = Grid::PREC;
    if mass.is_zero() || mass.is_nan() || mass.is_inf() {
        return Ok((v, e));
    }
    let scaled = |x: &Mpf| mp::mpf_mul(x, &step, lp, FAST);
    let v_im = v.1.clone().unwrap_or_else(Mpf::zero);
    let gap = mp::mpf_add(
        &mp::mpf_abs(&mp::mpf_sub(&scaled(sum_re), &v.0, lp, FAST), lp, FAST),
        &mp::mpf_abs(&mp::mpf_sub(&scaled(sum_im), &v_im, lp, FAST), lp, FAST),
        lp,
        FAST,
    );
    let agrees = !mp::mpf_gt(&gap, &mp::mpf_shift(&scaled(mass), -2));
    let larger = |x: &Mpf| mp::mpf_gt(&mp::mpf_abs(x, lp, FAST), &scaled(mass));
    if agrees || larger(&v.0) || larger(&v_im) {
        // Nothing was stepped over. When the error still misses the
        // goal and an interior sample holds a good share of the mass, the nodes
        // were too sparse around a peak: they crowd at the ends of an
        // interval, so split there. The peak lies only near that sample, so
        // if one split isn't enough, grade the pieces towards it: each is as
        // long as its distance from the sample.
        let goal = mp::mpf_shift(&scaled(mass), -prec);
        let interior = 1 < peak_at && peak_at + 1 < n;
        if !(interior && mp::mpf_gt(&mp::mpf_shift(peak, 5), mass)) {
            return Ok((v, e));
        }
        let mut graded = vec![peak_at];
        for k in 0..RESOLUTION_GRID_LOG2 {
            let away = 1i64 << k;
            graded.extend([peak_at - away, peak_at + away]);
        }
        graded.retain(|i| (1..n).contains(i));
        graded.sort_unstable();
        let mut best = (v, e);
        for breaks in [vec![peak_at], graded] {
            if !mp::mpf_gt(&best.1, &goal) {
                break;
            }
            let mut ends = vec![a.clone()];
            ends.extend(breaks.into_iter().map(&point));
            ends.push(b.clone());
            let split = integrate_pieces(f, &ends, prec)?;
            if mp::mpf_gt(&best.1, &split.1) {
                best = split;
            }
        }
        return Ok(best);
    }
    let mut ends = vec![a.clone()];
    ends.extend((1..n).map(&point));
    ends.push(b.clone());
    integrate_pieces(f, &ends, prec)
}

/// The sum of the quadratures between consecutive `ends`, and of their
/// error estimates.
fn integrate_pieces(
    f: &mut dyn FnMut(&Mpf, i64) -> Result<QVal, Fail>,
    ends: &[Mpf],
    prec: i64,
) -> Result<(QVal, Mpf), Fail> {
    let wp = prec + 10;
    let (mut re, mut im, mut err) = (Mpf::zero(), None::<Mpf>, Mpf::zero());
    for piece in ends.windows(2) {
        poll_interrupt()?;
        let ((piece_re, piece_im), piece_err) = quadts(&mut *f, &piece[0], &piece[1], prec)?;
        re = mp::mpf_add(&re, &piece_re, wp, FAST);
        if let Some(piece_im) = piece_im {
            im = Some(mp::mpf_add(
                &im.unwrap_or_else(Mpf::zero),
                &piece_im,
                wp,
                FAST,
            ));
        }
        err = mp::mpf_add(&err, &piece_err, wp, FAST);
    }
    Ok(((re, im), err))
}

/// The engine's interrupt check (host signals, deadlines, work budgets)
/// between the pieces of a long numeric loop.
pub(super) fn poll_interrupt() -> Result<(), Fail> {
    kernel::interrupt::check().map_err(|e| {
        kernel::build::defer_error(e);
        Fail::NotImpl
    })
}
