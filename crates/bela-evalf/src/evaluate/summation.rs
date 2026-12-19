use super::later_terms::LaterTerms;
use super::*;

mod singleton;
use singleton::{FiniteSupport, singleton_sum_cutoff};

/// `constant*i**exponent` with real numbers, `exponent < -1`. Its tail has
/// a closed form, always added to a sum cut short: the terms left out weigh
/// more than the first of them.
struct PSeries {
    constant: Expr,
    exponent: Expr,
}

/// An approximation of a sum by `euler_maclaurin_direct`.
struct Partial {
    /// The terms added directly, and the corrections.
    sum: Expr,
    /// The unevaluated integral of the terms after them.
    integral: Option<Expr>,
    /// About the error, without that of the integral.
    error: Expr,
}

/// A sum, evaluated with an error below one that was asked for.
struct Within {
    value: Res,
    /// Log2 of the error of the formula, where that, and not its integral,
    /// limits the digits.
    error: Option<bela_mp::exponent::Exponent>,
}

/// Whether `f` is a product or sum of powers and logarithms of `x > 1` in
/// which nothing cancels or oscillates: it keeps its digits at `x = exp(t)`.
fn is_algebraic_or_log(f: &Expr, x: &Expr) -> bool {
    let positive = |c: &Expr| is_number(c) && facts(c).positive() == Some(true);
    // x, and x scaled or shifted up
    let grows = |f: &Expr| {
        let is_term = |f: &Expr| f == x || positive(f);
        matches!(f.node(), Node::Add(_) | Node::Mul(_)) && f.args().iter().all(is_term) || f == x
    };
    match f.node() {
        _ if f == x || positive(f) => true,
        Node::Add(_) | Node::Mul(_) => f.args().iter().all(|f| is_algebraic_or_log(f, x)),
        Node::Func(Func::Log, args) => grows(&args[0]),
        Node::Pow([base, e]) => {
            is_number(e) && facts(e).real() == Some(true) && is_algebraic_or_log(base, x)
        }
        _ => false,
    }
}

/// Log2 of `eps*largest`, the size of the terms that don't count.
fn eps_bits(eps: &Mpf, largest: &Mpf) -> f64 {
    let size = |x: &Mpf| fastlog(Some(x)).to_f64();
    size(eps)
        + if largest.is_zero() {
            0.0
        } else {
            size(largest)
        }
}

impl PSeries {
    /// The integral of the summand from `a > 0` to infinity.
    fn integral_from(&self, c: &Context, a: &Expr) -> kernel::Result<Expr> {
        let rise = c.add_(vec![self.exponent.clone(), c.one()]);
        let end = c.mul_(vec![self.constant.clone(), c.pow(a, &rise)?]);
        Ok(c.div_(&end, &c.neg_(&rise)))
    }
}

impl Evaluator<'_> {
    /// `evalf_prod`: the product done when every limit spans an integer
    /// count, else its rewrite as a `Sum`.
    pub(super) fn evalf_prod(self, x: &Expr, prec: i64, o: &mut Opts) -> R {
        let counted = x.args()[1..].iter().all(|l| {
            let l = l.args();
            l.len() == 3
                && matches!(
                    self.sub_(&l[1], &l[2]).as_number(),
                    Some(Number::Integer(_))
                )
        });
        let err = |_: kernel::Error| Fail::NotImpl;
        let r = if counted {
            self.product_doit(x, true).map_err(err)?
        } else {
            // Product._eval_rewrite_as_Sum: exp(Sum(log(f), *limits))
            let a = x.args();
            let log = self.func(Func::Log, &a[..1]).map_err(err)?;
            let sum = self
                .limits_new_(kernel::expr::Compound::Sum, &log, a[1..].to_vec(), 1)
                .map_err(err)?;
            self.func(Func::Exp, &[sum]).map_err(err)?
        };
        if r == *x {
            return Err(Fail::NotImpl);
        }
        self.evalf_(&r, prec, o)
    }

    /// `evalf_sum`: an infinite hypergeometric series by `hypsum`, else
    /// direct summation through the `euler_maclaurin` of its terms (ending
    /// early once the terms are below `2**-prec`). The Euler-Maclaurin
    /// integral of longer sums isn't ported.
    pub(super) fn evalf_sum(self, x: &Expr, prec: i64, o: &mut Opts) -> R {
        let expr = match &o.subs {
            Some(subs) => self.subs_all(x, subs),
            None => x.clone(),
        };
        if !matches!(expr.node(), Node::Compound(kernel::expr::Compound::Sum, _)) {
            return self.evalf_(&expr, prec, o);
        }
        let args = expr.args().to_vec();
        if args.len() != 2 || args[1].args().len() != 3 {
            return Err(Fail::NotImpl);
        }
        let func = &args[0];
        if facts(func).zero() == Some(true) {
            return Ok(val(None, None, prec, 0));
        }
        let prec2 = prec + 10;
        let l = args[1].args();
        let (n, a, b) = (&l[0], &l[1], &l[2]);
        if matches!(b.node(), Node::Special(Special::Infinity)) {
            match singleton_sum_cutoff(func, n, a) {
                Some(FiniteSupport::Empty) => return Ok(val(None, None, prec, 0)),
                Some(FiniteSupport::First(first)) => {
                    let term = self.quietly(|| {
                        let term = self.subs_(first, n, a).ok()?;
                        (is_number(&term) && facts(&term).finite() == Some(true)).then_some(term)
                    });
                    if let Some(term) = term {
                        return self.evalf_(&term, prec, o);
                    }
                }
                None => {}
            }
        }
        // A small exact scale is not evidence that the remaining mass is
        // negligible. Estimate convergence and tails on the unscaled sum,
        // then restore the coefficient, retaining only the accuracy earned.
        let (scale, summand) = self.as_coeff_mul_rational(func);
        if let Some((num, den)) = scale.as_fraction()
            && !num.is_zero()
            && num.abs() < den
        {
            let sum = self.intern(Node::Compound(
                kernel::expr::Compound::Sum,
                vec![summand, args[1].clone()].into(),
            ));
            let scaled = self.raw_mul(vec![scale.expr(self.0), sum]);
            return self.evalf_mul(&scaled, prec, o);
        }
        if matches!(b.node(), Node::Special(Special::Infinity))
            && !matches!(a.node(), Node::Special(Special::NegativeInfinity))
        {
            if !is_number(a) {
                return Err(EvalfError::Type("Cannot convert symbols to int".into()).into());
            }
            if matches!(a.as_number(), Some(Number::Integer(_))) {
                // fast hypergeometric summation if possible, else (on
                // NotImplementedError) Euler-Maclaurin summation
                match self.accurate_hypsum(func, n, a, prec) {
                    // a zero sum: delta = prec - fastlog(0) is infinite,
                    // and hypsum "does not support inf prec"
                    Ok(None) | Err(Fail::NotImpl) => {}
                    Ok(Some(r)) => return Ok(r),
                    Err(e) => return Err(e),
                }
            }
        }
        let b_inf = matches!(b.node(), Node::Special(Special::Infinity));
        let power = match a.as_number() {
            Some(start) if b_inf && facts(a).positive() == Some(true) => {
                self.p_series(func, n).map(|f| (f, start))
            }
            _ => None,
        };
        // eps = Float(2.0)**(-prec)
        let mut eps_exponent = -prec;
        let mut start = a.clone();
        if let Some((f, a)) = &power {
            // A Float start: an exact power of a large integer would factor
            // it. The sum is at least its integral, which sets its scale.
            start = self.number(Number::Float(a.to_float(prec2 + 64)));
            let integral = f.integral_from(self.0, &start).map_err(|_| Fail::NotImpl)?;
            let least = self
                .evalf(&integral, 15, &EvalfOptions::default())
                .map_err(Fail::Err)?;
            if let Node::Number(Number::Float(v)) = least.node() {
                let scale = fastlog(Some(v.mpf())).to_i64().ok_or(Fail::NotImpl)?;
                eps_exponent += scale.min(0);
            }
        }
        let power = power.map(|(f, _)| f);
        // The error is absolute: a sum below 1, by its size or by the
        // cancellation of its terms, needs a smaller one, from another pass.
        let first = self.evalf_sum_within(
            (func, n, &start, b),
            (prec, prec2, eps_exponent),
            power.as_ref(),
            o,
        )?;
        let (Res::Val(q), Some(error)) = (&first.value, &first.error) else {
            return Ok(first.value);
        };
        let size = fastlog(q.re.as_ref()).max(fastlog(q.im.as_ref()));
        let wanted = size - prec;
        if power.is_some() || *error <= wanted {
            return Ok(first.value);
        }
        let Some(wanted) = wanted.to_i64().filter(|wanted| *wanted > -(1 << 20)) else {
            return Ok(first.value);
        };
        let second = self.evalf_sum_within(
            (func, n, &start, b),
            (prec, prec2 + (eps_exponent - wanted).max(0), wanted),
            None,
            o,
        );
        match second {
            Ok(second) => Ok(second.value),
            // The first value carries the accuracy it has.
            Err(Fail::NotImpl) => Ok(first.value),
            Err(error) => Err(error),
        }
    }

    /// `evalf_sum` with the error of the Euler-Maclaurin formula below
    /// `2**eps_exponent`.
    fn evalf_sum_within(
        self,
        (func, n, start, b): (&Expr, &Expr, &Expr, &Expr),
        (prec, prec2, eps_exponent): (i64, i64, i64),
        power: Option<&PSeries>,
        o: &mut Opts,
    ) -> Result<Within, Fail> {
        let b_inf = matches!(b.node(), Node::Special(Special::Infinity));
        let eps = mp::from_man_exp(Int::from(1), eps_exponent, 53, RND);
        let mut found: Option<(Partial, Option<Mpf>)> = None;
        for i in 1..=4 {
            let m = (1i64 << i) * prec;
            let partial = self.euler_maclaurin_direct(func, n, (start, b), m, &eps, power)?;
            // err.evalf(); `err <= eps`
            let ev = self
                .evalf(&partial.error, 15, &EvalfOptions::default())
                .map_err(Fail::Err)?;
            let errv = match ev.node() {
                Node::Number(Number::Float(f)) => Some(f.mpf().clone()),
                Node::Number(nn) if nn.is_zero() => None,
                Node::Special(Special::NaN) => return Err(Fail::NotImpl),
                _ => {
                    return Err(EvalfError::Type(
                        "cannot determine truth value of Relational".into(),
                    )
                    .into());
                }
            };
            let small = match &errv {
                None => true,
                Some(e) => mp::mpf_le(&mp::mpf_abs(e, 0, RND), &eps),
            };
            found = Some((partial, errv));
            if small {
                break;
            }
        }
        let (partial, errv) = found.expect("a pass");
        // err = fastlog(evalf(abs(err), 20, options)[0])
        let err = match &errv {
            None => bela_mp::exponent::Exponent::from(MINUS_INF),
            Some(e) => {
                let ae = mp::mpf_abs(e, dps_to_prec(20), RND);
                fastlog(Some(&ae))
            }
        };
        // An infinite tail that decays slowly: its unevaluated integral is
        // left to tanh-sinh quadrature, whose nodes reach only so far, and
        // the mass beyond them is in neither `s` nor `err`.
        // The integral of a p-series is exact.
        let Partial {
            mut sum, integral, ..
        } = partial;
        let mut tail = None;
        let with_integral = integral.is_some();
        if let Some(mut integral) = integral {
            if b_inf {
                tail = self.slow_tail_magnitude(func, n, prec2, 2 * prec2);
            }
            if let Some(mass) = &tail
                && let Some((over_log, left)) = self.tail_over_logarithm(&integral, prec2)
                && left.as_ref().is_none_or(|left| left < mass)
            {
                (integral, tail) = (over_log, left);
            }
            sum = self.add_(vec![sum, integral]);
        }
        let s = sum;
        let r = self.evalf_(&s, prec2, o)?;
        match r {
            Res::Zoo => Err(EvalfError::Type(
                "cannot unpack non-iterable ComplexInfinity object".into(),
            )
            .into()),
            Res::Val(mut q) => {
                if q.re.is_none() {
                    q.re_acc = accuracy_bound(&-&err);
                }
                if q.im.is_none() {
                    q.im_acc = accuracy_bound(&-&err);
                }
                // The derivatives of a power keep their signs, so the first
                // correction left out bounds the error. For another summand
                // it is an estimate, as is the first term left out.
                let within = |part: &Option<Mpf>, acc: i64| match part {
                    Some(v) => acc.min(accuracy_bound(&(fastlog(Some(v)) - err.clone())).max(1)),
                    None => acc,
                };
                let full = [q.re_acc, q.im_acc];
                q.re_acc = within(&q.re, q.re_acc);
                q.im_acc = within(&q.im, q.im_acc);
                let limits = errv.is_some()
                    && with_integral
                    && tail.is_none()
                    && full != [q.re_acc, q.im_acc];
                if q.re.is_none()
                    && q.im.is_none()
                    && let Some(e) = &errv
                {
                    // Every term is too small to matter: the size of one.
                    q = Quad {
                        re: Some(mp::mpf_abs(e, 53, RND)),
                        im: None,
                        re_acc: -1,
                        im_acc: 0,
                    };
                }
                if let Some(tail) = &tail {
                    let cap = |part: &Option<Mpf>, acc: i64| match part {
                        Some(v) => {
                            acc.min(accuracy_bound(&(fastlog(Some(v)) - tail.clone() - 2)).max(1))
                        }
                        None => acc,
                    };
                    q.re_acc = cap(&q.re, q.re_acc);
                    q.im_acc = cap(&q.im, q.im_acc);
                }
                Ok(Within {
                    value: Res::Val(q),
                    error: limits.then_some(err),
                })
            }
        }
    }

    /// `hypsum` with `prec` accurate bits, or those it has at the highest
    /// precision tried; `None` for a zero sum.
    fn accurate_hypsum(
        self,
        func: &Expr,
        n: &Expr,
        a: &Expr,
        prec: i64,
    ) -> Result<Option<Res>, Fail> {
        const MOST: i64 = 1 << 13;
        let mut work = prec + 10;
        loop {
            let sum = self.hypsum(func, n, a, work)?;
            let Some(accuracy) = sum.accuracy() else {
                // Richardson extrapolation, which checks its digits: again
                // with as many more as a small value needs.
                let size = fastlog(Some(&sum.value));
                if sum.value.is_zero() {
                    return Ok(None);
                }
                let delta = evalf_workprec(&(prec - &size))?;
                let v = if size < -10 {
                    self.hypsum(func, n, a, delta)?.value
                } else {
                    sum.value
                };
                let v = (!v.is_zero()).then_some(v);
                return Ok(Some(val(v, None, prec.min(delta), 0)));
            };
            if accuracy >= prec {
                return Ok(Some(real(sum.value, prec)));
            }
            if work >= MOST {
                let error = mp::mpf_shift(&Mpf::one(), sum.error.unwrap_or(-work));
                return Ok(Some(if accuracy < 1 {
                    real(error, -1)
                } else {
                    real(sum.value, accuracy)
                }));
            }
            // A value that isn't told from zero says nothing of its size.
            let missing = if accuracy < 1 { work } else { 0 };
            work = (work + (prec - accuracy).max(missing) + 4).min(MOST);
        }
    }

    /// `f` as the summand of a convergent p-series.
    fn p_series(self, f: &Expr, i: &Expr) -> Option<PSeries> {
        let factors = match f.node() {
            Node::Mul(args) => &args[..],
            _ => std::slice::from_ref(f),
        };
        let (mut constant, mut exponent) = (Vec::new(), None);
        for factor in factors {
            match factor.node() {
                Node::Pow([base, e]) if base == i && exponent.is_none() => {
                    exponent = Some(e.clone());
                }
                _ if is_number(factor) && facts(factor).real() == Some(true) => {
                    constant.push(factor.clone());
                }
                _ => return None,
            }
        }
        let e = exponent.filter(|e| is_number(e) && self.is_lt(e, &self.int(-1)) == Some(true))?;
        let (constant, exponent) = (self.mul_(constant), e);
        Some(PSeries { constant, exponent })
    }

    /// `Integral(f(x), (x, a, oo))` as that of `exp(t) f(exp(t))` over
    /// `t = log(x)`, with the mass it leaves out. A power that decays too
    /// slowly for quadrature, like `x**(-11/10)`, becomes an exponential,
    /// and `1/(x log(x)**2)` becomes `1/t**2`. Only for a summand built from
    /// powers and logarithms: `cos(x)` would oscillate ever faster.
    fn tail_over_logarithm(
        self,
        integral: &Expr,
        prec2: i64,
    ) -> Option<(Expr, Option<bela_mp::exponent::Exponent>)> {
        // `do_integral` leaves out the nodes of an exponential past this.
        const REACH: i64 = 40;
        self.quietly(|| {
            let f = &integral.args()[0];
            let limits = integral.args()[1].args();
            let (x, a, b) = (&limits[0], &limits[1], &limits[2]);
            if facts(a).positive() != Some(true) || !is_algebraic_or_log(f, x) {
                return None;
            }
            let t = self.real_dummy("t");
            let at = self.func(Func::Exp, std::slice::from_ref(&t)).ok()?;
            let g = self.mul_(vec![at.clone(), self.subs_(f, x, &at).ok()?]);
            let start = self.func(Func::Log, std::slice::from_ref(a)).ok()?;
            let left = self.slow_tail_magnitude(&g, &t, prec2, REACH);
            let over_log = self
                .limits_from(
                    kernel::expr::Compound::Integral,
                    &g,
                    &[(t, start, b.clone())],
                )
                .ok()?;
            Some((over_log, left))
        })
    }

    /// About log2 of the mass of a summand's tail that numeric evaluation
    /// can't see, or None when it is negligible or can't be told. The tail
    /// integral's tanh-sinh nodes reach roughly `x = 2**prec2`. With
    /// `g(x) = x f(x)`, the mass past `X = 2**reach` is the integral of
    /// `g` over `log x`, about `g(X) ln X / ln(g(X)/g(X**2))`: exact for a
    /// power of `x`, within a factor 1.4 for `1/(x log(x)**2)`, and far
    /// below `2**-prec` for a summand that decays like `x**-2` or faster.
    /// For `sum(1/(k*log(k)**2), (k, 2, oo))` it is about 1e-2: evalf(15)
    /// printed 2.10655 and evalf(30) 2.10703 (true 2.10974...) with full
    /// claimed accuracy, and comparisons trusted them. This is an estimate,
    /// not a bound: the value then carries only the accuracy it leaves, at
    /// least one bit.
    fn slow_tail_magnitude(
        self,
        f: &Expr,
        i: &Expr,
        prec2: i64,
        reach: i64,
    ) -> Option<bela_mp::exponent::Exponent> {
        let negligible = -prec2 - 64;
        // log2 of |x f(x)| at x = 2**k, with its fraction, computed with
        // `bits` bits; None for zero or a value that can't be told.
        let read = |k: i64, bits: i64| -> Option<(bela_mp::exponent::Exponent, f64)> {
            // A Float, so that exact heads (factorial, harmonic) never build
            // a number of 2**k digits.
            let x = mp::from_man_exp(Int::from(1), k, 53, RND);
            let options = EvalfOptions {
                maxn: bits / 3,
                ..EvalfOptions::default()
            };
            let v = self.quietly(|| {
                let fx = self.subs_(f, i, &self.float_mpf(x, bits, true)).ok()?;
                self.evalf(&fx, 15, &options).ok()
            })?;
            let Node::Number(Number::Float(fl)) = v.node() else {
                return None;
            };
            let m = fl.mpf();
            if m.is_zero() {
                return None;
            }
            let top = fastlog(Some(m));
            let unit = mp::mpf_shift(&mp::mpf_abs(m, 53, RND), -top.to_i64()?);
            Some((top + k, mp::to_float(&unit, RND).log2()))
        };
        // Terms of a summand can cancel at x: at 53 bits 1 + 1/x rounds to
        // 1, and 1/x - log(1 + 1/x), about x**-2, reads as 1/x, a divergent
        // sum. A reading that would count, or a zero, must hold with twice
        // the bits. One that never settles is mostly rounding error, above
        // the true value: keeping it claims too little, not too much.
        let weight = |k: i64| {
            let mut bits = 4 * k + 128;
            let mut last = read(k, bits);
            for _ in 0..3 {
                if last.as_ref().is_some_and(|(top, _)| *top < negligible) {
                    break;
                }
                bits *= 2;
                let next = read(k, bits);
                let settled = match (&last, &next) {
                    (Some((a, _)), Some((b, _))) => (a.clone() - b.clone())
                        .to_i64()
                        .is_some_and(|d| d.abs() <= 1),
                    (None, None) => true,
                    _ => false,
                };
                last = next;
                if settled {
                    break;
                }
            }
            last
        };
        // Past the range of the numbers, as for 1/(1 + exp(exp(x))), a closer
        // look tells as well: the summand decays.
        let mut k = reach;
        let (top, fraction) = loop {
            match weight(k) {
                Some(found) => break found,
                None if k < 16 => return None,
                None => k /= 2,
            }
        };
        if top < negligible {
            return None;
        }
        let ln_x = k as f64 * std::f64::consts::LN_2;
        // How far g falls from X to X**2, in nats. A flat g (or one that
        // can't be read) leaves the mass unbounded by this estimate: take
        // the slowest decay a double can tell.
        let fall = weight(2 * k)
            .and_then(|(t, fr)| {
                Some(((top.clone() - t).to_i64()? as f64 + fraction - fr) * std::f64::consts::LN_2)
            })
            .unwrap_or(f64::INFINITY)
            .max(1e-9);
        let tail = top + (fraction + (ln_x / fall).log2().max(-64.0)).ceil() as i64;
        (tail > -prec2).then_some(tail)
    }

    /// `Sum.euler_maclaurin(m, n=m, eps, eval_integral=False)`: the `m`
    /// leading terms added directly and the rest as its integral with `m`
    /// correction terms. A sharp peak among the rest, which the corrections
    /// at the ends don't see, is added directly too.
    fn euler_maclaurin_direct(
        self,
        f: &Expr,
        i: &Expr,
        (a, b): (&Expr, &Expr),
        m: i64,
        eps: &Mpf,
        power: Option<&PSeries>,
    ) -> Result<Partial, Fail> {
        let one = self.one();
        let done = |sum: Expr, error: Expr| Partial {
            sum,
            integral: None,
            error,
        };
        let (mut a, mut b, mut f) = (a.clone(), b.clone(), f.clone());
        if kernel::build::compare::is_comparable(&a)
            && kernel::build::compare::is_comparable(&b)
            && self.is_gt(&a, &b) == Some(true)
        {
            if self.sub_(&a, &b).is_one() {
                return Ok(done(self.zero(), self.zero()));
            }
            (a, b) = (self.add_(vec![b, one.clone()]), self.sub_(&a, &one));
            f = self.neg_(&f);
        }
        let b_inf = matches!(b.node(), Node::Special(Special::Infinity));
        let mut m = m;
        let count = self.add_(vec![self.sub_(&b, &a), one.clone()]);
        if let (Some(Number::Integer(_)), Some(Number::Integer(_))) = (a.as_number(), b.as_number())
        {
            if let Some(Number::Integer(c)) = count.as_number() {
                if let Some(c) = c.to_i64() {
                    m = m.min(c);
                }
            }
        }
        let at = |k: i64| -> Result<Expr, Fail> {
            let p = self.add_(vec![a.clone(), self.int(k)]);
            self.subs_(&f, i, &p).map_err(|_| Fail::NotImpl)
        };
        let eps_expr = self.float_mpf(eps.clone(), 53, true);
        // The largest term so far, at most 1: `eps` is relative to it.
        let mut largest = Mpf::zero();
        // `abs(t.evalf(3)) < eps`: a truth value, or the unevaluated
        // relational.
        let below = |t: &Expr, largest: &mut Mpf| -> Result<Result<bool, Expr>, Fail> {
            let v = self
                .evalf(t, 3, &EvalfOptions::default())
                .map_err(Fail::Err)?;
            let av = self.func_(Func::Abs, vec![v]);
            Ok(match av.node() {
                Node::Number(Number::Float(fl)) => {
                    let size = fl.mpf();
                    // A term without an accurate bit is too small to compute.
                    if fl.prec() > 1 && mp::mpf_gt(size, largest) {
                        *largest = if mp::mpf_lt(size, &Mpf::one()) {
                            size.clone()
                        } else {
                            Mpf::one()
                        };
                    }
                    Ok(mp::mpf_lt(size, eps)
                        && (largest.is_zero()
                            || mp::mpf_lt(size, &mp::mpf_mul(eps, largest, 53, RND))))
                }
                Node::Number(nn) => Ok(nn.is_zero() || nn.is_negative()),
                Node::Special(Special::Infinity | Special::ComplexInfinity) => Ok(false),
                Node::Special(Special::NaN) => {
                    return Err(EvalfError::Type("Invalid NaN comparison".into()).into());
                }
                _ => Err(self.intern(Node::Compound(
                    kernel::expr::Compound::StrictLessThan,
                    vec![av.clone(), eps_expr.clone()].into(),
                ))),
            })
        };
        let poly = self.is_expr_kind(
            &f,
            std::slice::from_ref(i),
            kernel::build::predicates::ExprKind::Polynomial,
        ) == Some(true);
        let mut s = self.zero();
        let (mut direct, digits_bits) = (m, m);
        if m > 0 {
            if poly {
                let mut terms = Vec::new();
                for k in 0..m {
                    terms.push(at(k)?);
                }
                s = self.add_(terms);
            } else {
                let term = at(0)?;
                if kernel::build::summation_support::truthy(&term) {
                    match below(&term, &mut largest)? {
                        // With no accumulated terms there is no scale for
                        // a relative stop, and the rest could be larger.
                        Ok(_) => {}
                        Err(_) => return Ok(done(term, self.zero())),
                    }
                }
                s = term;
                let later = LaterTerms {
                    context: self.0,
                    summand: &f,
                    index: i,
                    start: &a,
                    end: match count.as_number() {
                        Some(Number::Integer(c)) => c.to_i64(),
                        _ => None,
                    },
                };
                let mut k = 1;
                while k < direct {
                    super::evalf_integral::poll_interrupt()?;
                    let term = at(k)?;
                    match below(&term, &mut largest)? {
                        Ok(true)
                            if power.is_none()
                                && !term.is_zero()
                                && later.vanish(k, eps_bits(eps, &largest)) =>
                        {
                            return Ok(done(s, self.func_(Func::Abs, vec![term])));
                        }
                        Ok(_) => {}
                        Err(rel) => {
                            return Err(EvalfError::Type(format!(
                                "cannot determine truth value of Relational: {rel}"
                            ))
                            .into());
                        }
                    }
                    s = self.add_(vec![s, term]);
                    k += 1;
                    if k == direct && power.is_none() {
                        let eps = eps_bits(eps, &largest);
                        direct = later.past_sharp_peak(direct, digits_bits, eps)?;
                    }
                }
            }
            if count == self.int(direct) {
                return Ok(done(s, self.zero()));
            }
            a = self.add_(vec![a, self.int(direct)]);
        }
        if poly && !(is_number(&a) && is_number(&b) && is_number(&s)) {
            // The rest has free symbols: evalf can't do it.
            return Err(Fail::NotImpl);
        }
        // the rest: its integral (unevaluated) and `n = m` correction
        // terms from the derivatives at the ends
        let err = |_: kernel::Error| Fail::NotImpl;
        let x = self.dummy(Some("x"), &[], None).map_err(err)?;
        let fx = self.subs_(&f, i, &x).map_err(err)?;
        let integral = match power {
            Some(f) => {
                s = self.add_(vec![s, f.integral_from(self.0, &a).map_err(err)?]);
                None
            }
            None => Some(
                self.limits_from(
                    kernel::expr::Compound::Integral,
                    &fx,
                    &[(x, a.clone(), b.clone())],
                )
                .map_err(err)?,
            ),
        };
        let fpoint = |e: &Expr| -> Result<(Expr, Expr), Fail> {
            let fa = self.subs_(e, i, &a).map_err(err)?;
            if b_inf {
                return Ok((fa, self.zero()));
            }
            Ok((fa, self.subs_(e, i, &b).map_err(err)?))
        };
        let (fa, fb) = fpoint(&f)?;
        let iterm = self.div_(&self.add_(vec![fa, fb]), &self.int(2));
        let mut g = kernel::diff::diff(&f, i).map_err(err)?;
        let mut term = self.zero();
        let mut fact = num_bigint::BigInt::from(1);
        for k in 1..=m + 1 {
            let (ga, gb) = fpoint(&g)?;
            fact *= (2 * k - 1) * (2 * k);
            let c = kernel::build::exact_sequences::bernoulli_number((2 * k) as u64)
                / num_rational::BigRational::from_integer(fact.clone());
            term = self.mul_(vec![self.number_rat(c), self.sub_(&gb, &ga)]);
            if k > m {
                break;
            }
            if kernel::build::summation_support::truthy(&term) {
                let te = self
                    .evalf(&term, 3, &EvalfOptions::default())
                    .map_err(Fail::Err)?;
                if matches!(te.node(), Node::Special(Special::NaN)) {
                    // `(nan, nan)`: the caller's `err` is nan
                    return Err(Fail::NotImpl);
                }
                match below(&term, &mut largest)? {
                    Ok(true) => break,
                    Ok(false) => {}
                    Err(rel) => {
                        return Err(EvalfError::Type(format!(
                            "cannot determine truth value of Relational: {rel}"
                        ))
                        .into());
                    }
                }
            }
            s = self.add_(vec![s, term.clone()]);
            g = kernel::diff::diff(&kernel::diff::diff(&g, i).map_err(err)?, i).map_err(err)?;
        }
        Ok(Partial {
            sum: self.add_(vec![s, iterm]),
            integral,
            error: self.func_(Func::Abs, vec![term]),
        })
    }
}
