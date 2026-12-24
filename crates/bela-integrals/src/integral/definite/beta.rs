//! Finite ranges with a beta function: powers of `x` and of `b**m - x**m` on
//! `0..b`, powers of sine and cosine over quarters of a period, and powers of
//! the logarithms of both.
#[allow(unused_imports)]
use crate::prelude::*;
#[allow(unused_imports)]
use bela_simplify::prelude::*;

use super::mellin::Found;
use super::{TRIGONOMETRIC, first_order, has_func, illegal};
use crate::assume::{Fact, facts};
use crate::error::Result;
use crate::expr::{Compound, Context, Expr, Func, Node};
use crate::has;
use crate::hash::ExprMap;

/// The largest power of a logarithm.
const LOGARITHMS: usize = 4;
/// The largest number of quarters.
const QUARTERS: i64 = 8;

pub(super) fn integrate(
    c: &Context,
    f: &Expr,
    x: &Expr,
    a: &Expr,
    b: &Expr,
) -> Result<Option<Found>> {
    if facts(a).finite() != Some(true) || facts(b).finite() != Some(true) {
        return Ok(None);
    }
    if has_func(f, TRIGONOMETRIC) {
        if let Some(found) = quarters(c, f, x, a, b)? {
            return Ok(Some(found));
        }
        return match half_angles(c, f, x) {
            Some(f) => quarters(c, &f, x, a, b),
            None => Ok(None),
        };
    }
    if a.is_zero() && facts(b).positive() == Some(true) {
        return powers(c, f, x, b);
    }
    // From the other end.
    if b.is_zero() && facts(a).negative() == Some(true) {
        return powers(c, &c.subs_(f, x, &c.neg_(x))?, x, &c.neg_(a));
    }
    Ok(None)
}

/// `f` with `2*k*cos(u/2)**2` for `k + k*cos(u)` and the same for the sine.
fn half_angles(c: &Context, f: &Expr, x: &Expr) -> Option<Expr> {
    let mut map: ExprMap<Expr> = ExprMap::default();
    for e in crate::traverse::post_order(std::slice::from_ref(f)) {
        let Node::Add(terms) = e.node() else {
            continue;
        };
        if terms.len() != 2 || !has(&e, x) {
            continue;
        }
        let Some(cosine) = crate::traverse::post_order(std::slice::from_ref(&e))
            .into_iter()
            .find(|n| matches!(n.node(), Node::Func(Func::Cos, u) if has(&u[0], x)))
        else {
            continue;
        };
        let parts = c.linear_coeffs(&e, std::slice::from_ref(&cosine))?;
        let (slope, k) = (&parts[0], &parts[1]);
        if has(slope, x) || has(k, x) {
            continue;
        }
        let half = c.div_(&cosine.args()[0], &c.int(2));
        let root = if slope == k {
            c.func_(Func::Cos, vec![half])
        } else if c.add_(vec![slope.clone(), k.clone()]).is_zero() {
            c.func_(Func::Sin, vec![half])
        } else {
            continue;
        };
        let square = c.pow_(&root, &c.int(2));
        map.insert(e.clone(), c.mul_(vec![c.int(2), k.clone(), square]));
    }
    (!map.is_empty()).then(|| c.xreplace_one(f, &map))
}

/// `f` as a sum of `coefficient*u**p*v**q*log(u)**i*log(v)**j`, for positive
/// `u` and `v`.
pub(super) fn monomials(
    c: &Context,
    f: &Expr,
    (u, v): (&Expr, &Expr),
) -> Result<Option<Vec<(Expr, [Expr; 2], [usize; 2])>>> {
    let logs = [
        c.func_(Func::Log, vec![u.clone()]),
        c.func_(Func::Log, vec![v.clone()]),
    ];
    let f = c.expand_log_(f);
    let f = c.expand_(&f);
    let mut out = vec![];
    for t in c.make_add_args(&f) {
        let mut front = vec![];
        let mut p = [c.zero(), c.zero()];
        let mut n = [0usize; 2];
        for t in c.make_mul_args(&t) {
            let (base, power) = c.as_base_exp(&t);
            let which = [u, v].iter().position(|w| **w == base);
            if !has(&t, u) && !has(&t, v) {
                front.push(t);
            } else if let Some(k) = which
                && !has(&power, u)
                && !has(&power, v)
            {
                p[k] = c.add_(vec![p[k].clone(), power]);
            } else if let Some(k) = logs.iter().position(|l| *l == base)
                && let Some(j) = power.as_number().and_then(|j| j.as_integer()?.to_i64())
                && (1..=LOGARITHMS as i64).contains(&j)
            {
                n[k] += j as usize;
            } else {
                return Ok(None);
            }
        }
        if n.iter().sum::<usize>() > LOGARITHMS {
            return Ok(None);
        }
        out.push((c.mul_(front), p, n));
    }
    Ok(Some(out))
}

/// The derivative of `beta(p, q)*scale(p, q)`, `n` times by `p` and `q`, at
/// the given numbers; a limit where the logarithms remove a pole.
fn derivative(
    c: &Context,
    transform: &dyn Fn(&Expr, &Expr) -> Expr,
    at: &[Expr; 2],
    n: [usize; 2],
) -> Result<Option<Expr>> {
    let (p, q) = (
        c.dummy(Some("p"), &[], None)?,
        c.dummy(Some("q"), &[], None)?,
    );
    let mut d = transform(&p, &q);
    for (s, n) in [(&p, n[0]), (&q, n[1])] {
        for _ in 0..n {
            d = c.diff1(&d, s)?;
        }
    }
    let value = c.subs_(&c.subs_(&d, &p, &at[0])?, &q, &at[1])?;
    let _ = crate::build::take_pending_error();
    if !illegal(&value) {
        return Ok(Some(value));
    }
    if at.iter().any(|e| e.as_number().is_none()) {
        return Ok(None);
    }
    // One of the two is regular.
    for (s, s0, t, t0) in [(&p, &at[0], &q, &at[1]), (&q, &at[1], &p, &at[0])] {
        let there = c.subs_(&d, s, s0)?;
        let _ = crate::build::take_pending_error();
        if illegal(&there) {
            continue;
        }
        let limit = c.limit(&there, t, t0, "+");
        crate::interrupt::check_work()?;
        let _ = crate::build::take_pending_error();
        if let Ok(value) = limit
            && !illegal(&value)
        {
            return Ok(Some(value));
        }
    }
    Ok(None)
}

pub(super) fn beta(c: &Context, p: &Expr, q: &Expr) -> Expr {
    let gamma = |e: Expr| c.func_(Func::Gamma, vec![e]);
    let below = gamma(c.add_(vec![p.clone(), q.clone()]));
    c.mul_(vec![
        gamma(p.clone()),
        gamma(q.clone()),
        c.pow_(&below, &c.int(-1)),
    ])
}

/// The sum over the terms, each on its own convergent: the exponent of the
/// factor `k` has to be above `-1 - extra` for every logarithm of the other.
fn sum(
    c: &Context,
    terms: Vec<(Expr, [Expr; 2], [usize; 2])>,
    extra: i64,
    value: impl Fn(&[Expr; 2], [usize; 2]) -> Result<Option<Expr>>,
) -> Result<Option<Found>> {
    let mut values = vec![];
    let mut conditions = vec![];
    for (front, p, n) in terms {
        for k in 0..2 {
            let least = 1 + extra * n[1 - k] as i64;
            let gap = c.expand_(&c.add_(vec![c.re_(&p[k]), c.int(least)]));
            match facts(&gap).positive() {
                Some(true) => (),
                Some(false) => return Ok(None),
                None if n[1 - k] > 0 => return Ok(None),
                None => {
                    conditions.push(c.relational(Compound::StrictGreaterThan, &gap, &c.zero())?);
                }
            }
        }
        let Some(value) = value(&p, n)? else {
            return Ok(None);
        };
        values.push(c.mul_(vec![front, value]));
    }
    if values.is_empty() {
        return Ok(None);
    }
    Ok(Some(Found {
        value: first_order(c, &c.add_(values)),
        conditions,
    }))
}

/// `x**p*(b**m - x**m)**q` with logarithms over `0..b`.
fn powers(c: &Context, f: &Expr, x: &Expr, b: &Expr) -> Result<Option<Found>> {
    // The second linear function in a power of x.
    let mut second: Option<(Expr, Expr)> = None;
    for e in crate::traverse::post_order(std::slice::from_ref(f)) {
        let base = match e.node() {
            Node::Func(Func::Log, a) => &a[0],
            Node::Pow([base, p]) if !has(p, x) => base,
            _ => continue,
        };
        if !matches!(base.node(), Node::Add(_)) || !has(base, x) {
            continue;
        }
        let Some((h, m)) = super::power_variable(c, base, x)? else {
            return Ok(None);
        };
        let Some(parts) = c.linear_coeffs(&h, std::slice::from_ref(x)) else {
            return Ok(None);
        };
        let slope = c.neg_(&parts[0]);
        let edge = c.sub_(&parts[1], &c.mul_(vec![slope.clone(), c.pow_(b, &m)]));
        if facts(&slope).positive() != Some(true) || !c.expand_(&edge).is_zero() {
            return Ok(None);
        }
        if second.as_ref().is_some_and(|(s, _)| *s != *base) {
            return Ok(None);
        }
        second = Some((base.clone(), m));
        // The base is slope*(b**m - x**m).
        if !slope.is_one() {
            return Ok(None);
        }
    }
    let Some((base, m)) = second else {
        return Ok(None);
    };
    let v = c.dummy(Some("v"), &[(Fact::Positive, true)], None)?;
    let u = c.dummy(Some("u"), &[(Fact::Positive, true)], None)?;
    let f = c.xreplace1(&c.xreplace1(f, &base, &v), x, &u);
    let Some(terms) = monomials(c, &f, (&u, &v))? else {
        return Ok(None);
    };
    sum(c, terms, 1, |p, n| {
        // Integral(x**p*(b**m - x**m)**q) = b**(p + 1 + m*q)*beta(...)/m
        let transform = |p: &Expr, q: &Expr| {
            let p1 = c.add_(vec![p.clone(), c.one()]);
            let q1 = c.add_(vec![q.clone(), c.one()]);
            let size = c.add_(vec![p1.clone(), c.mul_(vec![m.clone(), q.clone()])]);
            c.mul_(vec![
                c.pow_(b, &size),
                beta(c, &c.div_(&p1, &m), &q1),
                c.pow_(&m, &c.int(-1)),
            ])
        };
        derivative(c, &transform, p, n)
    })
}

/// `f` over the quarters of a period from `a` to `b` as one function of the
/// sine and the cosine in the first quarter, which are positive, these two, and
/// `k` for functions of `k*x`.
pub(super) fn one_quarter(
    c: &Context,
    f: &Expr,
    x: &Expr,
    a: &Expr,
    b: &Expr,
) -> Result<Option<(Expr, [Expr; 2], Expr)>> {
    let mut rate: Option<Expr> = None;
    let (u, v) = (
        c.dummy(Some("u"), &[(Fact::Positive, true)], None)?,
        c.dummy(Some("v"), &[(Fact::Positive, true)], None)?,
    );
    let mut nodes = vec![];
    for e in crate::traverse::post_order(std::slice::from_ref(f)) {
        let Node::Func(g, args) = e.node() else {
            continue;
        };
        if !TRIGONOMETRIC.contains(g) || !has(&args[0], x) {
            continue;
        }
        let k = c.div_(&args[0], x);
        if has(&k, x) || facts(&k).positive() != Some(true) {
            return Ok(None);
        }
        if rate.get_or_insert_with(|| k.clone()) != &k {
            return Ok(None);
        }
        nodes.push((e.clone(), *g));
    }
    let Some(rate) = rate else {
        return Ok(None);
    };
    let quarter = |e: &Expr| -> Option<i64> {
        let turns = c.div_(&c.mul_(vec![c.int(2), rate.clone(), e.clone()]), &c.pi());
        turns.as_number()?.as_integer()?.to_i64()
    };
    let (Some(from), Some(to)) = (quarter(a), quarter(b)) else {
        return Ok(None);
    };
    if from >= to || to - from > QUARTERS {
        return Ok(None);
    }
    let mut parts = vec![];
    for j in from..to {
        // In odd quarters sine and cosine change places.
        let (sine, cosine) = match j.rem_euclid(4) {
            0 => (u.clone(), v.clone()),
            1 => (v.clone(), c.neg_(&u)),
            2 => (c.neg_(&u), c.neg_(&v)),
            _ => (c.neg_(&v), u.clone()),
        };
        let mut map: ExprMap<Expr> = ExprMap::default();
        for (e, g) in &nodes {
            let value = match g {
                Func::Sin => sine.clone(),
                Func::Cos => cosine.clone(),
                Func::Tan => c.div_(&sine, &cosine),
                Func::Cot => c.div_(&cosine, &sine),
                Func::Sec => c.pow_(&cosine, &c.int(-1)),
                _ => c.pow_(&sine, &c.int(-1)),
            };
            map.insert(e.clone(), value);
        }
        parts.push(c.xreplace_one(f, &map));
    }
    let f = c.add_(parts);
    Ok((!has(&f, x)).then_some((f, [u, v], rate)))
}

/// Powers of the sine and the cosine, and their logarithms, over quarters of a
/// period.
fn quarters(c: &Context, f: &Expr, x: &Expr, a: &Expr, b: &Expr) -> Result<Option<Found>> {
    let Some((f, [u, v], rate)) = one_quarter(c, f, x, a, b)? else {
        return Ok(None);
    };
    let Some(terms) = monomials(c, &f, (&u, &v))? else {
        return Ok(None);
    };
    let found = sum(c, terms, 2, |p, n| {
        let transform = |p: &Expr, q: &Expr| {
            let half = |e: &Expr| c.div_(&c.add_(vec![e.clone(), c.one()]), &c.int(2));
            c.div_(&beta(c, &half(p), &half(q)), &c.int(2))
        };
        derivative(c, &transform, p, n)
    })?;
    Ok(found.map(|mut found| {
        found.value = c.div_(&found.value, &rate);
        found
    }))
}
