//! Sums with harmonic numbers, by summation by parts.
//!
//! The summand is a polynomial in the harmonic numbers `H_r(k)` whose
//! coefficients are rational functions or hypergeometric terms of `k`. As
//! `H_r(k + 1) - H_r(k) = (k + 1)**-r`, the difference of `G*M`, for a product
//! `M` of harmonic numbers, is `(G(k + 1) - G(k))*M` plus terms of lower degree.
//! So the coefficients are summed one after another from the highest degree
//! down. A part `c/(k + 1)**r` of a coefficient, which has no such `G`, is
//! taken up by the next power of `H_r`.
use super::*;
#[allow(unused_imports)]
use crate::prelude::*;
#[allow(unused_imports)]
use bela_polytools::prelude::*;
use bela_simplify::prelude::*;

/// The largest shift `H(k + c)`, power, and order of a harmonic number.
const MAX_SHIFT: i64 = 8;
const MAX_POWER: i64 = 6;
/// How many products of harmonic numbers are summed at most.
const MAX_STEPS: usize = 40;
/// How many values of the finite sum are compared with direct sums.
const CHECKS: i64 = 6;

/// `coefficient * H_(r1)(k)**e1 * ...`, as `(exponents, coefficient)`.
type Terms = Vec<(Vec<usize>, Expr)>;

/// A sum from `a` to `n - 1`: `boundary(n) - boundary(a)`, the sum of `rest`,
/// and `Σ weight*H_1(k)/(k + 1)**q` for the `(q, weight)` in `euler`.
struct ByParts {
    boundary: Expr,
    rest: Expr,
    euler: Vec<(i64, Expr)>,
}

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub(crate) trait SummationsHarmonicContext {
    /// `Sum(f, (i, a, b))` for a summand with harmonic numbers, an integer
    /// `a`, and `b` infinite or not a number.
    fn harmonic_sum(&self, f: &Expr, i: &Expr, a: &Expr, b: &Expr) -> Result<Option<Expr>>;
}

impl SummationsHarmonicContext for crate::Context {
    fn harmonic_sum(&self, f: &Expr, i: &Expr, a: &Expr, b: &Expr) -> Result<Option<Expr>> {
        let Some(from) = a.as_number().and_then(|n| n.as_integer()?.to_i64()) else {
            return Ok(None);
        };
        let infinite = is_special(b, Special::Infinity);
        if from < 0 || !infinite && (b.as_number().is_some() || is_illegal(b)) {
            return Ok(None);
        }
        let harmonic = |n: &Expr| matches!(n.node(), Node::Func(Func::Harmonic, _)) && has(n, i);
        if !post_order(std::slice::from_ref(f)).iter().any(harmonic) {
            return Ok(None);
        }
        match summed(self, f, i, a, b, from) {
            Err(Error::Unsupported(_) | Error::NotImplemented(_)) => {
                let _ = crate::build::take_pending_error();
                Ok(None)
            }
            found => found,
        }
    }
}

fn summed(
    c: &crate::Context,
    f: &Expr,
    i: &Expr,
    a: &Expr,
    b: &Expr,
    from: i64,
) -> Result<Option<Expr>> {
    let infinite = is_special(b, Special::Infinity);
    let Some((orders, terms)) = read(c, f, i, from)? else {
        return Ok(None);
    };
    let Some(parts) = by_parts(c, i, from, &orders, terms, infinite)? else {
        return Ok(None);
    };
    let last = c.dummy(
        Some("n"),
        &[(Fact::Integer, true), (Fact::Positive, true)],
        None,
    )?;
    if infinite {
        return infinite_value(c, f, i, a, from, &parts, &last);
    }
    if c.free_symbols(b).iter().any(|s| has(f, s)) {
        // The summand depends on the end of the range, a symbol.
        if !matches!(b.node(), Node::Symbol(_))
            || facts(b).integer() != Some(true)
            || facts(b).nonnegative() != Some(true)
        {
            return Ok(None);
        }
        return finite_value(c, f, i, a, from, &parts, b);
    }
    let Some(value) = finite_value(c, f, i, a, from, &parts, &last)? else {
        return Ok(None);
    };
    c.subs_(&value, &last, b).map(Some)
}

/// The summand as a polynomial in harmonic numbers of `k` itself. `None` for
/// other terms, and when one of them is undefined at `from`.
fn read(c: &crate::Context, f: &Expr, k: &Expr, from: i64) -> Result<Option<(Vec<i64>, Terms)>> {
    let mut orders: Vec<i64> = vec![];
    let mut values: ExprMap<Expr> = ExprMap::default();
    let mut names: Vec<Expr> = vec![];
    for h in post_order(std::slice::from_ref(f)) {
        let Node::Func(Func::Harmonic, args) = h.node() else {
            continue;
        };
        if !has(&h, k) {
            continue;
        }
        let order = match args.get(1) {
            None => 1,
            Some(r) => match r.as_number().and_then(|n| n.as_integer()?.to_i64()) {
                Some(r) if (1..=MAX_POWER).contains(&r) => r,
                _ => return Ok(None),
            },
        };
        let shift = c.sub_(&args[0], k);
        let Some(shift) = shift
            .as_number()
            .and_then(|n| n.as_integer()?.to_i64())
            .filter(|s| s.abs() <= MAX_SHIFT && from + s >= 0)
        else {
            return Ok(None);
        };
        let at = match orders.iter().position(|r| *r == order) {
            Some(at) => at,
            None => {
                orders.push(order);
                names.push(c.dummy(Some("h"), &[], None)?);
                orders.len() - 1
            }
        };
        let mut value = vec![names[at].clone()];
        let one_over = |j: i64| {
            let base = c.add_(vec![k.clone(), c.int(j)]);
            c.pow_(&base, &c.int(-order))
        };
        value.extend((1..=shift).map(one_over));
        value.extend((shift + 1..=0).map(|j| c.neg_(&one_over(j))));
        values.insert(h.clone(), c.add_(value));
    }
    if orders.len() > 3 {
        return Ok(None);
    }
    let e = c.expand_(&c.xreplace_one(f, &values));
    let mut terms: Terms = vec![];
    for t in c.make_add_args(&e) {
        let mut powers = vec![0usize; orders.len()];
        let mut factors = vec![];
        for u in c.make_mul_args(&t) {
            let (base, exponent) = c.as_base_exp(&u);
            if let Some(at) = names.iter().position(|n| *n == base) {
                match exponent.as_number().and_then(|n| n.as_integer()?.to_i64()) {
                    Some(p) if (1..=MAX_POWER).contains(&p) => powers[at] += p as usize,
                    _ => return Ok(None),
                }
            } else if names.iter().any(|n| has(&u, n)) {
                return Ok(None);
            } else {
                factors.push(u);
            }
        }
        push(c, &mut terms, powers, c.mul_(factors));
    }
    Ok(Some((orders, terms)))
}

fn push(c: &crate::Context, terms: &mut Terms, powers: Vec<usize>, coefficient: Expr) {
    match terms.iter_mut().find(|(p, _)| *p == powers) {
        Some((_, e)) => *e = c.add_(vec![e.clone(), coefficient]),
        None => terms.push((powers, coefficient)),
    }
}

fn binomial(n: usize, k: usize) -> i64 {
    (0..k).fold(1i64, |b, j| b * (n - j) as i64 / (j + 1) as i64)
}

/// `M(k + 1) - M(k)` times `factor`, for the product `M` with these powers.
fn step(
    c: &crate::Context,
    k: &Expr,
    orders: &[i64],
    powers: &[usize],
    factor: &Expr,
    out: &mut Terms,
) {
    let next = c.add_(vec![k.clone(), c.one()]);
    let mut lower = vec![0usize; powers.len()];
    loop {
        if lower != powers {
            let mut parts = vec![factor.clone()];
            for ((&r, &p), &l) in orders.iter().zip(powers).zip(&lower) {
                parts.push(c.int(binomial(p, l)));
                parts.push(c.pow_(&next, &c.int(-r * (p - l) as i64)));
            }
            push(c, out, lower.clone(), c.mul_(parts));
        }
        let Some(at) = (0..powers.len()).find(|&i| lower[i] < powers[i]) else {
            return;
        };
        lower[at] += 1;
        lower[..at].fill(0);
    }
}

fn is_rational(c: &crate::Context, e: &Expr, k: &Expr) -> bool {
    c.is_expr_kind(
        e,
        std::slice::from_ref(k),
        crate::build::predicates::ExprKind::RationalFunction,
    ) == Some(true)
}

/// The sums of the coefficients of `(k + j)**-r` in the partial fractions of a
/// rational function over the integers `j`, for each order `r`.
fn integer_poles(c: &crate::Context, g: &Expr, k: &Expr) -> Result<Vec<(i64, Expr)>> {
    let mut found: Vec<(i64, Expr)> = vec![];
    for t in c.make_add_args(&c.apart_or_keep(g, k)?) {
        let (num, den) = c.as_numer_denom(&t);
        let (with, free): (Vec<Expr>, Vec<Expr>) =
            c.make_mul_args(&den).into_iter().partition(|e| has(e, k));
        let (free, with) = (c.mul_(free), c.mul_(with));
        let (base, power) = c.as_base_exp(&with);
        let Some(r) = power
            .as_number()
            .and_then(|n| n.as_integer()?.to_i64())
            .filter(|r| (1..=MAX_POWER).contains(r))
        else {
            continue;
        };
        let Some(line) = c.linear_coeffs(&base, std::slice::from_ref(k)) else {
            continue;
        };
        let root = c.div_(&line[1], &line[0]);
        if has(&num, k) || !matches!(root.as_number(), Some(Number::Integer(_))) {
            continue;
        }
        let value = c.div_(&num, &c.mul_(vec![free, c.pow_(&line[0], &c.int(r))]));
        match found.iter_mut().find(|(s, _)| *s == r) {
            Some((_, v)) => *v = c.add_(vec![v.clone(), value]),
            None => found.push((r, value)),
        }
    }
    found.retain(|(_, v)| !v.is_zero());
    Ok(found)
}

/// Whether a denominator vanishes at an integer from `from` on. Unknown roots
/// count as such.
fn has_pole(c: &crate::Context, e: &Expr, k: &Expr, from: i64) -> Result<bool> {
    let (_, den) = c.as_numer_denom(&c.together_(e));
    for t in c.make_mul_args(&den) {
        let (base, _) = c.as_base_exp(&t);
        let kk = std::slice::from_ref(k);
        if !has(&base, k)
            || c.is_expr_kind(&base, kk, crate::build::predicates::ExprKind::Polynomial)
                != Some(true)
        {
            continue;
        }
        let p = c.poly_new(&base, kk, None)?;
        let mut count = 0;
        let raw = c.roots_poly(&p, bela_polytools::roots::RootsOpts::default(), true)?;
        for (r, m) in c.roots_merge(raw) {
            count += m as i64;
            let d = c.sub_(&r, &c.int(from));
            let known = facts(&d);
            if known.integer() != Some(false) && known.negative() != Some(true) {
                return Ok(true);
            }
        }
        if count < c.poly_degree(&p, 0).unwrap_or(0) {
            return Ok(true);
        }
    }
    Ok(false)
}

/// `G` with `G(k + 1) - G(k) = g(k)`.
fn antidifference(c: &crate::Context, g: &Expr, k: &Expr) -> Result<Option<Expr>> {
    if g.is_zero() {
        return Ok(Some(c.zero()));
    }
    if !has(g, k) {
        return Ok(Some(c.mul_(vec![g.clone(), k.clone()])));
    }
    let Some(multiplier) = c.gosper_term(g, k)? else {
        return Ok(None);
    };
    let sum = c.mul_(vec![multiplier, g.clone()]);
    Ok(Some(if is_rational(c, &sum, k) {
        c.factor(&c.together_(&sum), &[])?
    } else {
        c.combsimp(&sum)?
    }))
}

fn by_parts(
    c: &crate::Context,
    k: &Expr,
    from: i64,
    orders: &[i64],
    mut terms: Terms,
    infinite: bool,
) -> Result<Option<ByParts>> {
    let next = c.add_(vec![k.clone(), c.one()]);
    let product = |powers: &[usize]| {
        c.mul_(
            orders
                .iter()
                .zip(powers)
                .map(|(&r, &p)| {
                    let h = if r == 1 {
                        vec![k.clone()]
                    } else {
                        vec![k.clone(), c.int(r)]
                    };
                    c.pow_(&c.func_(Func::Harmonic, h), &c.int(p as i64))
                })
                .collect(),
        )
    };
    let mut boundary = vec![];
    let mut euler = vec![];
    for _ in 0..MAX_STEPS {
        crate::interrupt::check_work()?;
        let Some(at) = (0..terms.len()).max_by_key(|&i| {
            let powers = &terms[i].0;
            (powers.iter().sum::<usize>(), powers.clone())
        }) else {
            return Ok(Some(ByParts {
                boundary: c.add_(boundary),
                rest: c.zero(),
                euler,
            }));
        };
        let (powers, g) = terms.swap_remove(at);
        let degree: usize = powers.iter().sum();
        let rational = is_rational(c, &g, k);
        let mut g = if rational {
            c.factor(&c.together_(&g), &[])?
        } else {
            c.combsimp(&g)?
        };
        if degree == 0 {
            if rational && !has_pole(c, &g, k, from)? {
                // The antidifference of (k + 1)**-r is H_r(k).
                let mut taken = vec![g.clone()];
                for (r, weight) in integer_poles(c, &g, k)? {
                    let h = if r == 1 {
                        vec![k.clone()]
                    } else {
                        vec![k.clone(), c.int(r)]
                    };
                    let h = c.func_(Func::Harmonic, h);
                    boundary.push(c.mul_(vec![weight.clone(), h]));
                    let pole = c.pow_(&next, &c.int(-r));
                    taken.push(c.neg_(&c.mul_(vec![weight, pole])));
                }
                let left = c.factor(&c.together_(&c.add_(taken)), &[])?;
                if let Some(sum) = antidifference(c, &left, k)?
                    && !has_pole(c, &sum, k, from)?
                {
                    boundary.push(sum);
                    g = c.zero();
                }
            }
            return Ok(Some(ByParts {
                boundary: c.add_(boundary),
                rest: g,
                euler,
            }));
        }
        if g.is_zero() {
            continue;
        }
        if degree > 2 * MAX_POWER as usize || has_pole(c, &g, k, from)? {
            return Ok(None);
        }
        let mut lower = antidifference(c, &g, k)?;
        if lower.is_none() && rational {
            let mut taken = vec![];
            for (r, weight) in integer_poles(c, &g, k)? {
                let pole = c.pow_(&next, &c.int(-r));
                if let Some(at) = orders.iter().position(|s| *s == r)
                    && powers[at] == degree
                {
                    // weight*H**p/(k + 1)**r is part of the step of H**(p + 1).
                    let mut higher = powers.clone();
                    higher[at] += 1;
                    let share = c.div_(&weight, &c.int(higher[at] as i64));
                    boundary.push(c.mul_(vec![share.clone(), product(&higher)]));
                    let mut parts = vec![];
                    step(c, k, orders, &higher, &c.neg_(&share), &mut parts);
                    for (p, e) in parts {
                        if p != powers {
                            push(c, &mut terms, p, e);
                        }
                    }
                } else if infinite && degree == 1 && r > 1 && orders.len() == 1 && orders[0] == 1 {
                    euler.push((r, weight.clone()));
                } else {
                    return Ok(None);
                }
                taken.push(c.neg_(&c.mul_(vec![weight, pole])));
            }
            if !taken.is_empty() {
                taken.push(g.clone());
                g = c.factor(&c.together_(&c.add_(taken)), &[])?;
                lower = antidifference(c, &g, k)?;
            }
        }
        let Some(sum) = lower else { return Ok(None) };
        if has_pole(c, &sum, k, from)? {
            return Ok(None);
        }
        boundary.push(c.mul_(vec![sum.clone(), product(&powers)]));
        let shifted = c.neg_(&c.subs_(&sum, k, &next)?);
        step(c, k, orders, &powers, &shifted, &mut terms);
    }
    Ok(None)
}

fn unevaluated(e: &Expr) -> bool {
    post_order(std::slice::from_ref(e))
        .iter()
        .any(crate::build::concrete::is_limits)
}

fn finite_value(
    c: &crate::Context,
    f: &Expr,
    k: &Expr,
    a: &Expr,
    from: i64,
    parts: &ByParts,
    last: &Expr,
) -> Result<Option<Expr>> {
    let rest = c.summation1(&parts.rest, k, a, last)?;
    // The Lerch function is no simpler than the sum.
    let lerch = |e: &Expr| matches!(e.node(), Node::Func(Func::Lerchphi, _));
    if unevaluated(&rest)
        || n_illegal(&rest) > 0
        || post_order(std::slice::from_ref(&rest)).iter().any(lerch)
    {
        return Ok(None);
    }
    let next = c.add_(vec![last.clone(), c.one()]);
    // H(n + 1) = H(n) + 1/(n + 1)
    let mut top: ExprMap<Expr> = ExprMap::default();
    let above = c.subs_(&parts.boundary, k, &next)?;
    for h in post_order(std::slice::from_ref(&above)) {
        if let Node::Func(Func::Harmonic, args) = h.node()
            && args[0] == next
        {
            let mut lower = args.to_vec();
            lower[0] = last.clone();
            let order = args.get(1).cloned().unwrap_or_else(|| c.one());
            let value = c.add_(vec![
                c.func_(Func::Harmonic, lower),
                c.pow_(&next, &c.neg_(&order)),
            ]);
            top.insert(h.clone(), value);
        }
    }
    let value = c.add_(vec![
        c.xreplace_one(&above, &top),
        c.neg_(&c.subs_(&parts.boundary, k, a)?),
        rest,
    ]);
    let value = tidy(c, &value)?;
    if n_illegal(&value) > 0 {
        return Ok(None);
    }
    Ok(agrees(c, f, k, from, &value, last)?.then_some(value))
}

/// The coefficient of every product of harmonic numbers in lowest terms.
fn tidy(c: &crate::Context, e: &Expr) -> Result<Expr> {
    let mut terms: Vec<(Expr, Expr)> = vec![];
    for t in c.make_add_args(&c.expand_(e)) {
        let (with, without): (Vec<Expr>, Vec<Expr>) =
            c.make_mul_args(&t).into_iter().partition(|u| {
                let (base, _) = c.as_base_exp(u);
                matches!(base.node(), Node::Func(Func::Harmonic, _)) && base.as_number().is_none()
            });
        let (h, g) = (c.mul_(with), c.mul_(without));
        match terms.iter_mut().find(|(k, _)| *k == h) {
            Some((_, v)) => *v = c.add_(vec![v.clone(), g]),
            None => terms.push((h, g)),
        }
    }
    let mut out = vec![];
    for (h, g) in terms {
        let short = c.factor(&c.together_(&g), &[])?;
        let short = if c.count_ops(&short) < c.count_ops(&g) {
            short
        } else {
            g
        };
        out.push(c.mul_(vec![short, h]));
    }
    Ok(c.add_(out))
}

/// Whether the value agrees with direct sums, for parameters at a rational.
fn agrees(
    c: &crate::Context,
    f: &Expr,
    k: &Expr,
    from: i64,
    value: &Expr,
    last: &Expr,
) -> Result<bool> {
    let mut parameters: Vec<Expr> = c
        .free_symbols(f)
        .into_iter()
        .filter(|s| s != k && s != last)
        .collect();
    crate::order::ordered(&mut parameters);
    let mut at: ExprMap<Expr> = ExprMap::default();
    for (j, s) in parameters.into_iter().enumerate() {
        let known = facts(&s);
        let j = j as i64;
        let v = if known.integer() == Some(true) {
            c.int(11 + 2 * j)
        } else {
            c.rat((3 + 2 * j).into(), 7.into())
        };
        at.insert(s, v);
    }
    let (f, value) = (c.xreplace_one(f, &at), c.xreplace_one(value, &at));
    let mut direct = c.zero();
    let joint = has(&f, last);
    for at_end in from..from + CHECKS {
        let n = c.int(at_end);
        if !joint {
            direct = c.add_(vec![direct, c.subs_(&f, k, &n)?]);
        }
        if facts(last).positive() == Some(true) && n.is_zero() {
            continue;
        }
        if joint {
            direct = c.zero();
            let there = c.subs_(&f, last, &n)?;
            for j in from..=at_end {
                direct = c.add_(vec![direct, c.subs_(&there, k, &c.int(j))?]);
            }
        }
        let closed = c.doit(&c.subs_(&value, last, &n)?)?;
        let difference = c.expand_(&c.sub_(&closed, &direct));
        if !difference.is_zero()
            && !crate::numeric::complex_value_evalf_bounded(c, &difference, 64)
                .is_some_and(|z| z.norm() < 1e-9)
        {
            return Ok(false);
        }
    }
    Ok(true)
}

/// `H_r(n)` for large `n` up to `O(n**-(r + 9))`.
fn asymptotic(c: &crate::Context, n: &Expr, r: i64) -> Expr {
    let mut terms = if r == 1 {
        vec![
            c.special(Special::EulerGamma),
            c.func_(Func::Log, vec![n.clone()]),
        ]
    } else {
        let power = c.pow_(n, &c.int(1 - r));
        vec![
            c.func_(Func::Zeta, vec![c.int(r)]),
            c.neg_(&c.div_(&power, &c.int(r - 1))),
        ]
    };
    terms.push(c.div_(&c.pow_(n, &c.int(-r)), &c.int(2)));
    // -B(2j)/(2j)! * r*(r + 1)*...*(r + 2j - 2) * n**(1 - r - 2j)
    let mut rising = r;
    for (j, (p, q)) in [(1, 12), (-1, 720), (1, 30240), (-1, 1_209_600)]
        .into_iter()
        .enumerate()
    {
        let j = j as i64 + 1;
        if j > 1 {
            rising *= (r + 2 * j - 3) * (r + 2 * j - 2);
        }
        terms.push(c.mul_(vec![
            c.rat((-p * rising).into(), q.into()),
            c.pow_(n, &c.int(1 - r - 2 * j)),
        ]));
    }
    c.add_(terms)
}

/// `Σ_{j >= 1} H_1(j)/j**q`, by Euler's formula.
fn euler_sum(c: &crate::Context, q: i64) -> Expr {
    let zeta = |s: i64| c.func_(Func::Zeta, vec![c.int(s)]);
    let mut terms = vec![c.mul_(vec![c.rat((q + 2).into(), 2.into()), zeta(q + 1)])];
    for j in 1..=q - 2 {
        let pair = c.mul_(vec![zeta(j + 1), zeta(q - j)]);
        terms.push(c.div_(&pair, &c.int(-2)));
    }
    c.add_(terms)
}

fn infinite_value(
    c: &crate::Context,
    f: &Expr,
    k: &Expr,
    a: &Expr,
    from: i64,
    parts: &ByParts,
    last: &Expr,
) -> Result<Option<Expr>> {
    let next = c.add_(vec![k.clone(), c.one()]);
    let h = c.func_(Func::Harmonic, vec![k.clone()]);
    let mut constant = vec![];
    for (q, weight) in &parts.euler {
        // Σ_{k >= a} H(k)/(k + 1)**q
        let mut value = vec![
            euler_sum(c, *q),
            c.neg_(&c.func_(Func::Zeta, vec![c.int(q + 1)])),
        ];
        let term = c.mul_(vec![h.clone(), c.pow_(&next, &c.int(-q))]);
        for j in 0..from {
            value.push(c.neg_(&c.subs_(&term, k, &c.int(j))?));
        }
        constant.push(c.mul_(vec![weight.clone(), c.add_(value)]));
    }
    // The parts must have limits of their own; else only their sum may.
    let limit = |e: &Expr| -> Result<Option<Expr>> {
        let mut large: ExprMap<Expr> = ExprMap::default();
        for h in post_order(std::slice::from_ref(e)) {
            if let Node::Func(Func::Harmonic, args) = h.node()
                && has(&h, last)
            {
                let order = args
                    .get(1)
                    .map_or(Some(1), |r| r.as_number()?.as_integer()?.to_i64());
                let Some(r) = order else { return Ok(None) };
                let shift = c.sub_(&args[0], last);
                let Some(shift) = shift.as_number().and_then(|n| n.as_integer()?.to_i64()) else {
                    return Ok(None);
                };
                let at = c.add_(vec![last.clone(), c.int(shift)]);
                large.insert(h.clone(), asymptotic(c, &at, r));
            }
        }
        let e = c.xreplace_one(e, &large);
        match c.limit(&e, last, &c.oo(), "-") {
            Ok(v)
                if !unevaluated(&v)
                    && !has(&v, last)
                    && !matches!(v.node(), Node::Compound(Compound::Limit, _)) =>
            {
                Ok(Some(v))
            }
            _ => {
                crate::interrupt::check_work()?;
                let _ = crate::build::take_pending_error();
                Ok(None)
            }
        }
    };
    if growth(c, &parts.boundary, k)? > 6 {
        return Ok(None);
    }
    let at_top = c.subs_(&parts.boundary, k, last)?;
    let bottom = c.neg_(&c.subs_(&parts.boundary, k, a)?);
    if n_illegal(&bottom) > 0 {
        return Ok(None);
    }
    let top = limit(&at_top)?;
    let rest = c.summation1(&parts.rest, k, a, &c.oo())?;
    let finite = |e: &Expr| !unevaluated(e) && n_illegal(e) == 0;
    let value = if let Some(top) = top.filter(|t| finite(t))
        && finite(&rest)
    {
        c.add_(vec![top, rest])
    } else {
        let rest = c.summation1(&parts.rest, k, a, last)?;
        if unevaluated(&rest) {
            return Ok(None);
        }
        let Some(value) = limit(&c.add_(vec![at_top, rest]))? else {
            return Ok(None);
        };
        value
    };
    constant.push(bottom);
    constant.push(value);
    let value = c.add_(constant);
    if is_nan(&value) || is_special(&value, Special::ComplexInfinity) {
        return Ok(None);
    }
    if is_illegal(&value) {
        return Ok(Some(value));
    }
    Ok(near(c, f, k, from, &value)?.then_some(value))
}

/// The degree of a polynomial growth of the coefficients, at most.
fn growth(c: &crate::Context, e: &Expr, k: &Expr) -> Result<i64> {
    let mut degree = 0;
    for t in c.make_add_args(&c.expand_(e)) {
        for u in c.make_mul_args(&t) {
            let (base, exponent) = c.as_base_exp(&u);
            if base == *k {
                match exponent.as_number().and_then(|n| n.as_integer()?.to_i64()) {
                    Some(p) => degree = degree.max(p),
                    None => return Ok(i64::MAX),
                }
            }
        }
    }
    Ok(degree)
}

/// Whether partial sums come close to the value: their distance shrinks as
/// the number of terms doubles, as it does for a tail `log(n)**p/n`.
fn near(c: &crate::Context, f: &Expr, k: &Expr, from: i64, value: &Expr) -> Result<bool> {
    let number = |e: &Expr| crate::numeric::complex_value_evalf_bounded(c, e, 64);
    let Some(value) = number(value) else {
        return Ok(false);
    };
    let mut sum = num_complex::Complex64::new(0.0, 0.0);
    let mut distances = vec![];
    for j in 0..128 {
        crate::interrupt::check_work()?;
        let Some(term) = number(&c.subs_(f, k, &c.int(from + j))?) else {
            return Ok(false);
        };
        sum += term;
        if matches!(j, 31 | 63 | 127) {
            distances.push((sum - value).norm());
        }
    }
    let small = 1e-9 * value.norm().max(1.0);
    Ok(distances[2] <= small
        || distances[2] < 0.75 * distances[1] && distances[1] < 0.8 * distances[0])
}
