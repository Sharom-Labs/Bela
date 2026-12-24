//! `Integral(x**(s - 1)*log(x)**n*g(x), (x, 0, oo))` for a `g` that is, in some
//! power of `x`, rational, a power of a linear function times a polynomial, or
//! rational in an exponential function.
//!
//! The Mellin transform of `g` has a closed form in `s` on the strip where the
//! integral converges, and each derivative by `s` gives a logarithm. Where the
//! parts of `g` have strips of their own, their transforms continue
//! analytically to the strip of the sum.
#[allow(unused_imports)]
use crate::prelude::*;
#[allow(unused_imports)]
use bela_simplify::prelude::*;
#[allow(unused_imports)]
use bela_polytools::prelude::*;

use super::{first_order, illegal};
use crate::assume::{Fact, facts};
use crate::error::Result;
use crate::expr::{Compound, Context, Expr, Func, Node};
use crate::has;

/// The largest power of a logarithm.
const LOGARITHMS: usize = 6;
/// The largest degree of a denominator.
const DEGREE: i64 = 12;

/// A value, and the conditions for the integral to converge that aren't known
/// to hold.
pub(super) struct Found {
    pub value: Expr,
    pub conditions: Vec<Expr>,
}

/// The integral of `f` over the positive numbers. `x` is positive.
pub(super) fn half_line(c: &Context, f: &Expr, x: &Expr) -> Result<Option<Found>> {
    let mut values = vec![];
    let mut conditions = vec![];
    for (n, g) in by_logarithms(c, f, x)?.into_iter().flatten().enumerate() {
        if g.is_zero() {
            continue;
        }
        let Some(mut found) = single(c, &g, x, n)? else {
            return Ok(None);
        };
        values.push(found.value);
        conditions.append(&mut found.conditions);
    }
    if values.is_empty() {
        return Ok(None);
    }
    Ok(Some(Found {
        value: c.add_(values),
        conditions,
    }))
}

/// The coefficients of `f` by powers of `log(x)`.
fn by_logarithms(c: &Context, f: &Expr, x: &Expr) -> Result<Option<Vec<Expr>>> {
    let l = c.dummy(Some("L"), &[], None)?;
    let mut g = f.clone();
    for e in crate::traverse::post_order(std::slice::from_ref(f)) {
        if let Node::Func(Func::Log, a) = e.node()
            && has(&a[0], x)
        {
            // log(k*x**p)
            let (k, power) = c.as_independent_sym(&a[0], x);
            let (base, p) = c.as_base_exp(&power);
            if base != *x || facts(&k).positive() != Some(true) || facts(&p).real() != Some(true) {
                continue;
            }
            let there = c.add_(vec![
                c.func_(Func::Log, vec![k]),
                c.mul_(vec![p, l.clone()]),
            ]);
            g = c.xreplace1(&g, &e, &there);
        }
    }
    let mut out = vec![];
    let mut factorial = 1i64;
    for n in 0..=LOGARITHMS {
        let at = c.subs_(&g, &l, &c.zero())?;
        out.push(c.div_(&at, &c.int(factorial)));
        g = c.diff1(&g, &l)?;
        if g.is_zero() {
            return Ok(Some(out));
        }
        factorial *= n as i64 + 1;
    }
    Ok(None)
}

/// The integral of `log(x)**n*f(x)`.
fn single(c: &Context, f: &Expr, x: &Expr, n: usize) -> Result<Option<Found>> {
    let f = c.powsimp(f, false, crate::build::power_options::Combine::Exp, false);
    let mut outside = vec![];
    let mut p = c.zero();
    let mut inside = vec![];
    for t in c.make_mul_args(&f) {
        let (base, power) = c.as_base_exp(&t);
        if !has(&t, x) {
            outside.push(t);
        } else if base == *x && !has(&power, x) {
            p = c.add_(vec![p, power]);
        } else {
            inside.push(t);
        }
    }
    let g = c.mul_(inside);
    if !has(&g, x) {
        return Ok(None);
    }
    let s = c.add_(vec![p, c.one()]);
    let mut found = match exponential(c, &g, x, &s, n)? {
        Some(found) => Some(found),
        None => in_power(c, &g, x, &s, n)?,
    };
    if found.is_none() && n == 0 && facts(&s).zero() != Some(true) {
        found = by_parts(c, &g, x, &s)?;
    }
    Ok(found.map(|mut found| {
        outside.push(found.value);
        found.value = c.mul_(outside);
        found
    }))
}

/// For a logarithm or an inverse function `g`, the integral of `-x**s*g'/s`.
///
/// `x**s*g` has to vanish at both ends. Where the integral of `x**s*g'`
/// converges, it does at an end where `g` does. At one where `g` has another
/// limit or grows like a logarithm, it does for `re(s) > 0` at zero, and for
/// `re(s) < 0` at infinity.
fn by_parts(c: &Context, g: &Expr, x: &Expr, s: &Expr) -> Result<Option<Found>> {
    if !matches!(
        g.node(),
        Node::Func(Func::Log | Func::Atan | Func::Acot | Func::Atanh | Func::Acoth, _)
    ) {
        return Ok(None);
    }
    let mut bounds = [None, None];
    for (bound, (end, side)) in bounds
        .iter_mut()
        .zip([(c.zero(), "+"), (c.special(crate::expr::Special::Infinity), "-")])
    {
        let limit = c.limit(g, x, &end, side);
        crate::interrupt::check_work()?;
        let failed = crate::build::take_pending_error().is_some();
        let Some(limit) = limit.ok().filter(|e| !failed && !has(e, x)) else {
            return Ok(None);
        };
        if illegal(&limit) || facts(&limit).zero() == Some(false) {
            *bound = Some(c.zero());
        } else if facts(&limit).zero().is_none() {
            return Ok(None);
        }
    }
    let Some(conditions) = strip(c, s, bounds[0].as_ref(), bounds[1].as_ref())? else {
        return Ok(None);
    };
    if conditions.is_empty() && facts(s).zero() != Some(false) {
        return Ok(None);
    }
    let slope = c.together_(&c.diff1(g, x)?);
    let next = c.add_(vec![s.clone(), c.one()]);
    let found = match exponential(c, &slope, x, &next, 0)? {
        Some(found) => Some(found),
        None => in_power(c, &slope, x, &next, 0)?,
    };
    Ok(found.map(|mut found| {
        found.value = c.neg_(&c.div_(&found.value, s));
        found.conditions.extend(conditions);
        found
    }))
}

/// What must hold for `low < re(s) < high`; `None` if that is false.
fn strip(
    c: &Context,
    s: &Expr,
    low: Option<&Expr>,
    high: Option<&Expr>,
) -> Result<Option<Vec<Expr>>> {
    let re = c.re_(s);
    let mut open = vec![];
    for (above, below) in [(Some(&re), low), (high, Some(&re))] {
        let (Some(above), Some(below)) = (above, below) else {
            continue;
        };
        let gap = c.expand_(&c.sub_(above, below));
        match facts(&gap).positive() {
            Some(true) => (),
            Some(false) => return Ok(None),
            None => open.push(c.relational(Compound::StrictGreaterThan, &gap, &c.zero())?),
        }
    }
    Ok(Some(open))
}

/// The `n`-th derivative of `transform` by `s` at `at`, a limit if the
/// transform has a removable singularity there.
fn derivative_at(
    c: &Context,
    transform: &Expr,
    s: &Expr,
    at: &Expr,
    n: usize,
) -> Result<Option<Expr>> {
    let mut d = transform.clone();
    for _ in 0..n {
        d = c.diff1(&d, s)?;
    }
    let value = c.subs_(&d, s, at)?;
    let _ = crate::build::take_pending_error();
    if !illegal(&value) {
        return Ok(Some(value));
    }
    if at.as_number().is_none() {
        return Ok(None);
    }
    let Ok(value) = c.limit(&d, s, at, "+") else {
        crate::interrupt::check_work()?;
        let _ = crate::build::take_pending_error();
        return Ok(None);
    };
    Ok((!illegal(&value) && !has(&value, s)).then_some(value))
}

/// `g` as a function of a power of `x`: with `y = x**m`, the integral is that
/// of `y**(s/m - 1)*log(y)**n*h(y)`, divided by `m**(n + 1)`.
fn in_power(c: &Context, g: &Expr, x: &Expr, s: &Expr, n: usize) -> Result<Option<Found>> {
    let Some((h, m)) = super::power_variable(c, g, x)? else {
        return Ok(None);
    };
    let at = c.div_(s, &m);
    let found = match rational(c, &h, x, &at, n)? {
        Some(found) => Some(found),
        None => linear_power(c, &h, x, &at, n)?,
    };
    Ok(found.map(|mut found| {
        let scale = c.pow_(&m, &c.int(-1 - n as i64));
        found.value = c.mul_(vec![scale, found.value]);
        found
    }))
}

/// Numerator and denominator without common factors, both polynomials in `x`.
fn fraction(c: &Context, g: &Expr, x: &Expr) -> Result<Option<(Expr, Expr)>> {
    let gens = std::slice::from_ref(x);
    let Ok(g) = c.cancel(g, &[]) else {
        let _ = crate::build::take_pending_error();
        return Ok(None);
    };
    let (p, q) = c.as_numer_denom(&g);
    let degree = |e: &Expr| -> Option<i64> {
        let p = c.as_poly_opt(e, gens).ok()??;
        c.poly_degree(&p, 0).or(Some(-1))
    };
    let (Some(_), Some(d)) = (degree(&p), degree(&q)) else {
        let _ = crate::build::take_pending_error();
        return Ok(None);
    };
    Ok((d <= DEGREE).then_some((p, q)))
}

/// The coefficients from the constant one.
fn coefficients(c: &Context, p: &Expr, x: &Expr) -> Result<Vec<Expr>> {
    let p = c.poly_new(p, std::slice::from_ref(x), None)?;
    let mut list = c.poly_all_coeffs(&p)?;
    list.reverse();
    Ok(list)
}

/// The order of the zero of a polynomial at `x = 0`.
fn valuation(list: &[Expr]) -> i64 {
    list.iter().take_while(|e| e.is_zero()).count() as i64
}

/// The roots of a polynomial with how often they occur, if all are known.
fn roots(c: &Context, p: &Expr, x: &Expr) -> Result<Option<Vec<(Expr, i64)>>> {
    let p = c.poly_new(p, std::slice::from_ref(x), None)?;
    let Ok(raw) = c.roots_poly(&p, bela_polytools::roots::RootsOpts::default(), true) else {
        crate::interrupt::check_work()?;
        let _ = crate::build::take_pending_error();
        return Ok(None);
    };
    let list: Vec<(Expr, i64)> = c
        .roots_merge(raw)
        .into_iter()
        .map(|(r, k)| (r, k as i64))
        .collect();
    let count: i64 = list.iter().map(|r| r.1).sum();
    Ok((count == c.poly_degree(&p, 0).unwrap_or(0)).then_some(list))
}

/// Whether two roots are certainly different.
fn distinct(c: &Context, list: &[(Expr, i64)]) -> bool {
    list.iter().enumerate().all(|(i, (a, _))| {
        list[..i]
            .iter()
            .all(|(b, _)| facts(&c.sub_(a, b)).zero() == Some(false))
    })
}

/// The Taylor coefficients of `(x - r)**k*p/q` at `r`, up to `x**(k - 1)`.
fn principal_part(
    c: &Context,
    p: &Expr,
    q: &Expr,
    x: &Expr,
    (r, k): (&Expr, i64),
) -> Result<Vec<Expr>> {
    let shifted = |e: &Expr| -> Result<Vec<Expr>> {
        let e = c.subs_(e, x, &c.add_(vec![x.clone(), r.clone()]))?;
        let e = c.expand_(&e);
        let mut list: Vec<Expr> = coefficients(c, &e, x)?
            .iter()
            .map(|t| simple_number(c, &c.expand_(t)))
            .collect();
        list.resize(list.len().max(2 * k as usize), c.zero());
        Ok(list)
    };
    let (p, q) = (shifted(p)?, shifted(q)?);
    let q = &q[k as usize..];
    let mut out: Vec<Expr> = vec![];
    for j in 0..k as usize {
        let mut terms = vec![p[j].clone()];
        for (i, t) in out.iter().enumerate() {
            terms.push(c.neg_(&c.mul_(vec![t.clone(), q[j - i].clone()])));
        }
        let t = c.div_(&c.add_(terms), &q[0]);
        out.push(simple_number(c, &t));
    }
    Ok(out)
}

/// A constant with radicals in lowest terms.
fn simple_number(c: &Context, e: &Expr) -> Expr {
    if e.as_number().is_some() {
        return e.clone();
    }
    let value = c.radsimp(e, true, 4).unwrap_or_else(|_| e.clone());
    let _ = crate::build::take_pending_error();
    c.expand_(&value)
}

/// A rational `h`: the keyhole contour around the positive axis gives
/// `pi/sin(pi*s)` times the sum of the residues of `(-z)**(s - 1)*h(z)`.
fn rational(c: &Context, h: &Expr, x: &Expr, s: &Expr, n: usize) -> Result<Option<Found>> {
    let Some((p, q)) = fraction(c, h, x)? else {
        return Ok(None);
    };
    let (ps, qs) = (coefficients(c, &p, x)?, coefficients(c, &q, x)?);
    if qs.len() < 2 || ps.iter().all(Expr::is_zero) {
        return Ok(None);
    }
    // Without a coefficient that may be zero at either end.
    let certain = |e: Option<&Expr>| e.is_some_and(|e| facts(e).zero() == Some(false));
    if !certain(qs.last()) || !certain(qs.iter().find(|e| !e.is_zero())) {
        return Ok(None);
    }
    // The strip, and h without the powers of x in front.
    let low = valuation(&qs) - valuation(&ps);
    let high = qs.len() as i64 - ps.len() as i64;
    let Some(conditions) = strip(c, s, Some(&c.int(low)), Some(&c.int(high)))? else {
        return Ok(None);
    };
    let number = s.as_number().is_some();
    if !number && high - low > 1 {
        // The closed form is undefined at the integers in between.
        return Ok(None);
    }
    let shift = valuation(&qs);
    let q = c.expand_(&c.div_(&q, &c.pow_(x, &c.int(shift))));
    let s = c.sub_(s, &c.int(shift));
    let Some(poles) = roots(c, &q, x)? else {
        return Ok(None);
    };
    if !distinct(c, &poles) {
        return Ok(None);
    }
    let real = ps.iter().chain(&qs).all(|e| facts(e).real() == Some(true));
    let t = c.dummy(Some("t"), &[(Fact::Real, true)], None)?;
    let mut sum = vec![];
    for (z, k) in &poles {
        let back = c.neg_(z);
        let im = c.im_(z);
        let side = facts(&im);
        let on_axis = side.zero() == Some(true);
        if on_axis && z.is_one() && *k == 1 && n > 0 && number {
            // The logarithm removes this pole: the principal value has the
            // residue times -pi*cot(pi*s), and that has a finite derivative.
            let parts = principal_part(c, &p, &q, x, (z, 1))?;
            let turn = c.mul_(vec![c.pi(), t.clone()]);
            sum.push(c.mul_(vec![
                parts[0].clone(),
                c.func_(Func::Cos, vec![turn]),
            ]));
            continue;
        }
        // A pole on the path.
        if on_axis && facts(&back).positive() != Some(true) || side.zero().is_none() {
            return Ok(None);
        }
        let half = real && !on_axis;
        if half && side.negative() == Some(true) {
            continue;
        }
        if half && side.positive() != Some(true) {
            return Ok(None);
        }
        let size = simple_number(c, &c.func_(Func::Abs, vec![back.clone()]));
        let angle = c.func_(Func::Arg, vec![back.clone()]);
        if crate::traverse::post_order(std::slice::from_ref(&angle))
            .iter()
            .any(|e| matches!(e.node(), Node::Func(Func::Arg | Func::Atan2, _)))
        {
            return Ok(None);
        }
        let parts = principal_part(c, &p, &q, x, (z, *k))?;
        // (-z)**t has the derivatives (-1)**j*t*(t - 1)*...*(-z)**(t - j).
        let mut falling = c.one();
        for j in 0..*k {
            if j > 0 {
                let next = c.sub_(&c.int(j - 1), &t);
                falling = c.mul_(vec![falling, next, c.rat(1.into(), j.into())]);
            }
            let power = c.sub_(&t, &c.int(j));
            let turn = c.mul_(vec![angle.clone(), power.clone()]);
            let (cos, sin) = (
                c.func_(Func::Cos, vec![turn.clone()]),
                c.func_(Func::Sin, vec![turn]),
            );
            let a = &parts[(k - 1 - j) as usize];
            let around = if half {
                let Some((re, im)) = c.as_real_imag(a, true, None) else {
                    return Ok(None);
                };
                let real = c.sub_(&c.mul_(vec![re, cos]), &c.mul_(vec![im, sin]));
                c.mul_(vec![c.int(2), real])
            } else {
                let i_sin = c.mul_(vec![c.imaginary_unit(), sin]);
                c.mul_(vec![a.clone(), c.add_(vec![cos, i_sin])])
            };
            sum.push(c.mul_(vec![falling.clone(), c.pow_(&size, &power), around]));
        }
    }
    let sum = c.add_(sum);
    let at = c.sub_(&s, &c.one());
    let turns = facts(&s);
    if turns.integer() == Some(true) && number {
        let Some(value) = quotient_by_sine(c, &sum, &t, &at, n)? else {
            return Ok(None);
        };
        return Ok(Some(Found { value, conditions }));
    }
    // sin(pi*s) = -sin(pi*t)
    let sine = c.func_(Func::Sin, vec![c.mul_(vec![c.pi(), t.clone()])]);
    let transform = c.neg_(&c.div_(&c.mul_(vec![c.pi(), sum]), &sine));
    let Some(value) = derivative_at(c, &transform, &t, &at, n)? else {
        return Ok(None);
    };
    let value = if number {
        simple_number(c, &c.expand_(&value))
    } else {
        value
    };
    Ok(Some(Found { value, conditions }))
}

/// The `n`-th derivative of `-pi*g(t)/sin(pi*t)` at an integer where `g`
/// vanishes, from the power series of both.
fn quotient_by_sine(
    c: &Context,
    g: &Expr,
    t: &Expr,
    at: &Expr,
    n: usize,
) -> Result<Option<Expr>> {
    let mut d = g.clone();
    let mut series = vec![];
    let mut factorial = 1i64;
    for j in 0..=n + 1 {
        let value = c.expand_(&c.subs_(&d, t, at)?);
        let value = simple_number(c, &value);
        if j == 0 {
            let small = |z: num_complex::Complex64| z.norm() < 1e-9;
            if !value.is_zero()
                && !crate::numeric::complex_value_evalf_bounded(c, &value, 64).is_some_and(small)
            {
                return Ok(None);
            }
        } else {
            factorial *= j as i64;
            series.push(c.div_(&value, &c.int(factorial)));
        }
        d = c.diff1(&d, t)?;
    }
    // sin(pi*(at + e))/(pi*e) up to its sign: 1 - pi**2*e**2/6 + ...
    let mut sine = vec![];
    let mut term = c.one();
    for j in 0..=n {
        if j % 2 == 1 {
            sine.push(c.zero());
            continue;
        }
        if j > 0 {
            let j = j as i64;
            let square = c.pow_(&c.pi(), &c.int(2));
            term = c.mul_(vec![term, square, c.rat((-1).into(), (j * (j + 1)).into())]);
        }
        sine.push(term.clone());
    }
    let mut quotient: Vec<Expr> = vec![];
    for j in 0..=n {
        let mut terms = vec![series[j].clone()];
        for (i, q) in quotient.iter().enumerate() {
            terms.push(c.neg_(&c.mul_(vec![q.clone(), sine[j - i].clone()])));
        }
        quotient.push(c.expand_(&c.add_(terms)));
    }
    let sign = if facts(at).even() == Some(true) { -1 } else { 1 };
    let factorial: i64 = (1..=n as i64).product();
    let value = c.mul_(vec![c.int(sign * factorial), quotient[n].clone()]);
    Ok(Some(c.expand_(&value)))
}

/// `h = p(y)*(d + k*y)**(-q)*log(d + k*y)**j` with a polynomial `p`: beta
/// functions, and derivatives by `q`.
fn linear_power(c: &Context, h: &Expr, y: &Expr, s: &Expr, n: usize) -> Result<Option<Found>> {
    let gens = std::slice::from_ref(y);
    let mut base: Option<(Expr, Expr)> = None;
    let mut power = c.zero();
    let mut logarithms = 0usize;
    let mut rest = vec![];
    // The multiple of the common linear function, if `e` is one.
    let mut multiple = |e: &Expr| -> Option<Expr> {
        let parts = c.linear_coeffs(e, gens)?;
        let (k, d) = (&parts[0], &parts[1]);
        let positive = |e: &Expr| facts(e).positive() == Some(true);
        if !positive(k) || !positive(d) {
            return None;
        }
        match &base {
            None => {
                base = Some((k.clone(), d.clone()));
                Some(c.one())
            }
            Some((k0, d0)) => {
                let ratio = c.div_(k, k0);
                let same = c.expand_(&c.sub_(&c.mul_(vec![ratio.clone(), d0.clone()]), d));
                same.is_zero().then_some(ratio)
            }
        }
    };
    for t in c.make_mul_args(h) {
        let (b, e) = c.as_base_exp(&t);
        if let Node::Func(Func::Log, a) = b.node()
            && let Some(j) = e.as_number().and_then(|j| j.as_integer()?.to_i64())
            && (1..=3).contains(&j)
        {
            if multiple(&a[0]) != Some(c.one()) || logarithms > 0 {
                return Ok(None);
            }
            logarithms = j as usize;
        } else if !has(&e, y)
            && (facts(&e).nonnegative() != Some(true) || facts(&e).integer() == Some(false))
            && let Some(ratio) = multiple(&b)
        {
            power = c.sub_(&power, &e);
            rest.push(c.pow_(&ratio, &e));
        } else {
            rest.push(t);
        }
    }
    let Some((k, d)) = base else {
        return Ok(None);
    };
    let p = c.expand_(&c.mul_(rest));
    if !matches!(c.as_poly_opt(&p, gens), Ok(Some(_))) {
        let _ = crate::build::take_pending_error();
        return Ok(None);
    }
    let list = coefficients(c, &p, y)?;
    let mut low = c.int(-valuation(&list));
    if d.is_one() {
        low = c.sub_(&low, &c.int(logarithms as i64));
    }
    let high = c.sub_(&power, &c.int(list.len() as i64 - 1));
    let Some(conditions) = strip(c, s, Some(&low), Some(&high))? else {
        return Ok(None);
    };
    let several = list.iter().filter(|e| !e.is_zero()).count() > 1;
    if s.as_number().is_none() && (several || logarithms > 0) {
        return Ok(None);
    }
    let t = c.dummy(Some("s"), &[], None)?;
    let q = c.dummy(Some("q"), &[], None)?;
    let mut sum = vec![];
    for (j, a) in list.iter().enumerate() {
        if a.is_zero() {
            continue;
        }
        let u = c.add_(vec![t.clone(), c.int(j as i64)]);
        let gamma = |e: Expr| c.func_(Func::Gamma, vec![e]);
        sum.push(c.mul_(vec![
            a.clone(),
            c.pow_(&d, &c.sub_(&u, &q)),
            c.pow_(&k, &c.neg_(&u)),
            gamma(u.clone()),
            gamma(c.sub_(&q, &u)),
            c.pow_(&gamma(q.clone()), &c.int(-1)),
        ]));
    }
    let transform = c.add_(sum);
    let Some(by_q) = derivative_at(c, &transform, &q, &power, logarithms)? else {
        return Ok(None);
    };
    let by_q = if logarithms % 2 == 1 { c.neg_(&by_q) } else { by_q };
    let Some(value) = derivative_at(c, &by_q, &t, s, n)? else {
        return Ok(None);
    };
    Ok(Some(Found {
        value: first_order(c, &value),
        conditions,
    }))
}

/// A `g` rational in `u = exp(-r*x)`, `r > 0`: in partial fractions, each
/// geometric series is integrated term by term, which gives `gamma(s)` times
/// polylogarithms of order `s, s - 1, ...`.
fn exponential(c: &Context, g: &Expr, x: &Expr, s: &Expr, n: usize) -> Result<Option<Found>> {
    let g = if super::has_func(g, super::HYPERBOLIC) {
        c.rewrite(g, crate::rewrite::Target::Exp)?
    } else {
        g.clone()
    };
    let Some((h, u, rate)) = in_exponential(c, &g, x)? else {
        return Ok(None);
    };
    let Some((p, q)) = fraction(c, &h, &u)? else {
        return Ok(None);
    };
    let (ps, qs) = (coefficients(c, &p, &u)?, coefficients(c, &q, &u)?);
    // The limit for large x has to be zero.
    if valuation(&qs) >= valuation(&ps) {
        return Ok(None);
    }
    let Some(poles) = roots(c, &q, &u)? else {
        return Ok(None);
    };
    if !distinct(c, &poles) {
        return Ok(None);
    }
    let one = c.one();
    let mut order = 0;
    for (r, k) in &poles {
        if r.is_one() {
            order = *k;
            continue;
        }
        let on_axis = facts(&c.im_(r)).zero();
        let outside = facts(r).nonpositive() == Some(true)
            || facts(&c.sub_(r, &one)).positive() == Some(true);
        if on_axis == Some(false) || on_axis == Some(true) && outside {
            continue;
        }
        // A pole on the path, or one that may be there.
        return Ok(None);
    }
    if order == 0 {
        let mut top = p.clone();
        for _ in 0..DEGREE {
            match facts(&c.subs_(&top, &u, &one)?).zero() {
                Some(true) => (),
                Some(false) => break,
                None => return Ok(None),
            }
            order -= 1;
            top = c.diff1(&top, &u)?;
        }
    }
    let Some(conditions) = strip(c, s, Some(&c.int(order)), None)? else {
        return Ok(None);
    };
    if s.as_number().is_none() && order < 0 {
        return Ok(None);
    }
    // The polynomial part, without its constant: that of the whole is zero.
    let gens = std::slice::from_ref(&u);
    let (pp, qp) = (c.poly_new(&p, gens, None)?, c.poly_new(&q, gens, None)?);
    let whole = coefficients(c, &c.poly_as_expr(&c.poly_quo(&pp, &qp)?), &u)?;
    let t = c.dummy(Some("s"), &[], None)?;
    let mut sum = vec![];
    for (j, a) in whole.iter().enumerate().skip(1) {
        if !a.is_zero() {
            sum.push(c.mul_(vec![
                a.clone(),
                c.pow_(&c.int(j as i64), &c.neg_(&t)),
            ]));
        }
    }
    for (r, k) in &poles {
        let parts = principal_part(c, &p, &q, &u, (r, *k))?;
        let inverse = c.div_(&one, r);
        // The coefficient of m**l in that of (u/r)**m.
        let mut by_power = vec![c.zero(); *k as usize];
        for j in 1..=*k {
            let a = &parts[(k - j) as usize];
            // binomial(m + j - 1, j - 1) as a polynomial in m
            let mut rising = vec![one.clone()];
            for i in 1..j {
                let mut next = vec![c.zero(); rising.len() + 1];
                for (l, t) in rising.iter().enumerate() {
                    next[l] = c.add_(vec![next[l].clone(), t.clone()]);
                    let up = c.mul_(vec![t.clone(), c.rat(1.into(), i.into())]);
                    next[l + 1] = c.add_(vec![next[l + 1].clone(), up]);
                }
                rising = next;
            }
            let front = c.mul_(vec![a.clone(), c.pow_(&c.neg_(r), &c.int(-j))]);
            for (l, t) in rising.into_iter().enumerate() {
                by_power[l] = c.add_(vec![
                    by_power[l].clone(),
                    c.mul_(vec![front.clone(), t]),
                ]);
            }
        }
        for (l, a) in by_power.into_iter().enumerate() {
            let a = simple_number(c, &a);
            if a.is_zero() {
                continue;
            }
            let order = c.sub_(&t, &c.int(l as i64));
            let series = if inverse.is_one() {
                c.func_(Func::Zeta, vec![order])
            } else if inverse == c.int(-1) {
                c.neg_(&c.func_(Func::DirichletEta, vec![order]))
            } else {
                c.func_(Func::Polylog, vec![order, inverse.clone()])
            };
            sum.push(c.mul_(vec![a, series]));
        }
    }
    let transform = c.mul_(vec![
        c.func_(Func::Gamma, vec![t.clone()]),
        c.pow_(&rate, &c.neg_(&t)),
        c.add_(sum),
    ]);
    let Some(value) = derivative_at(c, &transform, &t, s, n)? else {
        return Ok(None);
    };
    Ok(Some(Found {
        value: super::simple_polylogarithms(c, &value)?,
        conditions,
    }))
}

/// `g(x) = h(exp(-r*x))`: `h`, its variable, and `r > 0`.
fn in_exponential(c: &Context, g: &Expr, x: &Expr) -> Result<Option<(Expr, Expr, Expr)>> {
    let mut found: Vec<(Expr, Expr, Expr)> = vec![];
    for e in crate::traverse::post_order(std::slice::from_ref(g)) {
        let (b, power) = c.as_base_exp(&e);
        if has(&b, x) || !has(&power, x) || !matches!(e.node(), Node::Func(Func::Exp, _) | Node::Pow(_))
        {
            continue;
        }
        let Some(parts) = c.linear_coeffs(&power, std::slice::from_ref(x)) else {
            return Ok(None);
        };
        let log = c.func_(Func::Log, vec![b.clone()]);
        let slope = c.mul_(vec![parts[0].clone(), log]);
        found.push((e.clone(), slope, c.pow_(&b, &parts[1])));
    }
    let Some((_, first, _)) = found.first().cloned() else {
        return Ok(None);
    };
    let ratios: Option<Vec<_>> = found
        .iter()
        .map(|(_, slope, _)| c.div_(slope, &first).as_number()?.to_big_rational())
        .collect();
    let Some(unit) = ratios.and_then(|r| super::common_measure(&r)) else {
        return Ok(None);
    };
    let unit = c.number(crate::number::Number::from_big_rational(unit));
    let mut rate = c.mul_(vec![unit, first]);
    match (facts(&rate).positive(), facts(&rate).negative()) {
        (Some(true), _) => (),
        (_, Some(true)) => rate = c.neg_(&rate),
        _ => return Ok(None),
    }
    let u = c.dummy(Some("u"), &[(Fact::Positive, true)], None)?;
    let mut h = g.clone();
    // The largest first: they may contain each other's arguments.
    for (e, slope, front) in found.into_iter().rev() {
        let power = c.neg_(&c.div_(&slope, &rate));
        h = c.xreplace1(&h, &e, &c.mul_(vec![front, c.pow_(&u, &power)]));
    }
    Ok((!has(&h, x)).then_some((h, u, rate)))
}
