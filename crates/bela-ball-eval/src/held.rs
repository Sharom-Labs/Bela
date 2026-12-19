//! Held integrals, sums and products inside a ball evaluation.
//!
//! An integral over a finite interval uses Taylor-model quadrature: on each
//! piece [m - r, m + r] the series at m is integrated exactly and the
//! Lagrange remainder is bounded by the degree-N coefficient enclosed over
//! the whole piece, so the result is an enclosure, not an estimate. Pieces
//! are bisected until the remainder fits the precision's budget; a piece
//! with no Taylor model (a non-analytic point) is enclosed by its width
//! times the integrand's range over it, and bisected the same way. A sum or
//! product with finite integer limits is evaluated term by term. A sum to
//! infinity is certified when its terms have the form c * B(k)^(r*k) with a
//! root-test bound: the head is summed term by term and the tail enclosed by
//! a geometric series. Other infinite limits are `Unsupported`.
use crate::taylor::series;
use crate::{Failure, Result};
use std::cmp::Ordering;
use std::collections::HashMap;
use bela_ball::{Ball, Dyadic, Precision, Truth};
use bela_core::{Compound, Expr, Func, Node, Number, Special};

const MAX_PIECES: usize = 4096;
const MAX_TERMS: i64 = 100_000;

type Evaluate<'a> = dyn FnMut(&Expr, &HashMap<Expr, Ball>) -> Result<Ball> + 'a;

fn limits(e: &Expr) -> Result<(Expr, Expr, Expr, Expr)> {
    let args = e.args();
    if let [f, tuple] = args
        && let Node::Compound(Compound::Tuple, items) = tuple.node()
        && let [x, a, b] = &items[..]
        && matches!(x.node(), Node::Symbol(_))
    {
        return Ok((f.clone(), x.clone(), a.clone(), b.clone()));
    }
    Err(Failure::Unsupported(
        "held operation without one (variable, lower, upper) limit",
    ))
}

fn half(x: &Dyadic) -> Result<Dyadic> {
    Ok(Dyadic::new(x.coefficient().clone(), x.exponent() - 1)?)
}

fn ball_power(r: &Ball, n: usize, p: Precision) -> Result<Ball> {
    let mut out = Ball::integer(1)?;
    for _ in 0..n {
        out = out.mul(r, p)?;
    }
    Ok(out)
}

// ∫ over [m - r, m + r], with its remainder folded into the radius.
fn piece(
    f: &Expr,
    x: &Expr,
    m: &Dyadic,
    r: &Dyadic,
    order: usize,
    p: Precision,
) -> Result<(Ball, Dyadic)> {
    let point = series(f, x, &Ball::exact(m.clone()), order - 1, p)?;
    let span = Ball::new(m.clone(), r.clone())?;
    let top = series(f, x, &span, order, p)?
        .pop()
        .expect("degree N coefficient");
    let radius = Ball::exact(r.clone());
    let mut sum = Ball::integer(0)?;
    for (k, c) in point.iter().enumerate().step_by(2) {
        let weight = ball_power(&radius, k + 1, p)?
            .mul(&Ball::integer(2)?, p)?
            .div(&Ball::integer(k as i64 + 1)?, p)?;
        sum = sum.add(&c.mul(&weight, p)?, p)?;
    }
    let remainder = top
        .abs()?
        .mul(&ball_power(&radius, order + 1, p)?, p)?
        .mul(&Ball::integer(2)?, p)?
        .div(&Ball::integer(order as i64 + 1)?, p)?
        .bounds()?
        .1;
    Ok((sum, remainder))
}

fn widen(value: &Ball, by: &Dyadic) -> Result<Ball> {
    let (lo, hi) = value.bounds()?;
    Ok(Ball::from_bounds(lo.sub(by)?, hi.add(by)?)?)
}

/// A definite integral of an analytic integrand over a finite interval.
pub(crate) fn integral(e: &Expr, p: Precision, evaluate: &mut Evaluate<'_>) -> Result<Ball> {
    let (f, x, a, b) = limits(e)?;
    let none = HashMap::new();
    let (a, b) = (evaluate(&a, &none)?, evaluate(&b, &none)?);
    // Integrate between the exact midpoints; a limit's own radius adds at
    // most |f| over that limit's ball times the radius.
    let mut slack = Dyadic::integer(0)?;
    for end in [&a, &b] {
        if !end.is_exact() {
            let size = evaluate(&f, &HashMap::from([(x.clone(), end.clone())]))?;
            slack = slack.add(
                &size
                    .abs()?
                    .mul(&Ball::exact(end.radius().clone()), p)?
                    .bounds()?
                    .1,
            )?;
        }
    }
    let (lo, hi) = (a.midpoint().clone(), b.midpoint().clone());
    let (lo, hi, sign) = match lo.compare(&hi)? {
        Ordering::Equal => return widen(&Ball::integer(0)?, &slack),
        Ordering::Less => (lo, hi, false),
        Ordering::Greater => (hi, lo, true),
    };
    let order = (p.bits() as usize / 6).clamp(8, 48);
    // Absolute budget 2^-(bits - 4) across the interval, shared by width.
    let width = hi.sub(&lo)?;
    let budget = Dyadic::new(1.into(), 4 - i64::from(p.bits()))?;
    let mut total = Ball::integer(0)?;
    let mut pending = vec![(lo, hi)];
    let mut pieces = 0;
    while let Some((l, h)) = pending.pop() {
        pieces += 1;
        let r = half(&h.sub(&l)?)?;
        let m = l.add(&r)?;
        let (value, remainder) = match piece(&f, &x, &m, &r, order, p) {
            Ok(found) => found,
            // No Taylor model on this piece because the integrand is not
            // analytic there (a domain failure, as x**x at 0; unsupported
            // functions still fail): the integral lies in the piece's
            // width times the integrand's range over the piece. The
            // range's radius counts as the remainder, so the piece is
            // bisected until that fits its share.
            Err(Failure::Ball(_)) => {
                let span = Ball::new(m.clone(), r.clone())?;
                let range = evaluate(&f, &HashMap::from([(x.clone(), span)]))?;
                let whole = range.mul(&Ball::exact(h.sub(&l)?), p)?;
                (
                    Ball::exact(whole.midpoint().clone()),
                    whole.radius().clone(),
                )
            }
            Err(failure) => return Err(failure),
        };
        let share = Ball::exact(budget.clone())
            .mul(&Ball::exact(h.sub(&l)?), p)?
            .div(&Ball::exact(width.clone()), p)?
            .bounds()?
            .0;
        if remainder.compare(&share)? == Ordering::Greater && pieces + pending.len() < MAX_PIECES {
            pending.push((m.clone(), h));
            pending.push((l, m));
            continue;
        }
        total = total.add(&widen(&value, &remainder)?, p)?;
    }
    let total = widen(&total, &slack)?;
    Ok(if sign { total.neg() } else { total })
}

fn integer_limit(value: &Ball) -> Result<i64> {
    let (lo, hi) = value.bounds()?;
    if !value.is_exact() || lo.compare(&hi)? != Ordering::Equal || lo.exponent() < 0 {
        return Err(Failure::Unsupported(
            "sum or product limit that is not a finite integer",
        ));
    }
    let n = lo.coefficient() << lo.exponent() as usize;
    i64::try_from(n).map_err(|_| Failure::Unsupported("sum or product limit out of range"))
}

/// A sum or product over finite integer limits, term by term.
pub(crate) fn finite(
    e: &Expr,
    product: bool,
    p: Precision,
    evaluate: &mut Evaluate<'_>,
) -> Result<Ball> {
    let (f, k, a, b) = limits(e)?;
    if !product && matches!(b.node(), Node::Special(Special::Infinity)) {
        return infinite_sum(&f, &k, &a, p, evaluate);
    }
    let none = HashMap::new();
    let (a, b) = (
        integer_limit(&evaluate(&a, &none)?)?,
        integer_limit(&evaluate(&b, &none)?)?,
    );
    if b < a - 1 {
        return Err(Failure::Unsupported("sum or product with reversed limits"));
    }
    if b.saturating_sub(a) >= MAX_TERMS {
        return Err(Failure::Unsupported("sum or product with too many terms"));
    }
    let mut acc = Ball::integer(i32::from(product))?;
    for n in a..=b {
        let term = evaluate(&f, &HashMap::from([(k.clone(), Ball::integer(n)?)]))?;
        acc = if product {
            acc.mul(&term, p)?
        } else {
            acc.add(&term, p)?
        };
    }
    Ok(acc)
}

fn contains(e: &Expr, k: &Expr) -> bool {
    e == k || e.args().iter().any(|a| contains(a, k))
}

/// Whether `e` is positive and non-decreasing in `k` for real k >= 1, by its
/// structure (false means "not shown", not "decreasing").
fn grows(e: &Expr, k: &Expr) -> bool {
    match e.node() {
        Node::Symbol(_) => e == k,
        Node::Number(n) => n.is_positive(),
        Node::Special(Special::Pi | Special::E) => true,
        Node::Add(args) | Node::Mul(args) => args.iter().all(|a| grows(a, k)),
        Node::Pow([base, exponent]) => match exponent.as_number() {
            Some(n) => n.is_positive() && grows(base, k),
            // A constant base of at least 1 to a growing power.
            None => {
                base.as_number()
                    .is_some_and(|b| b.cmp_value(&Number::one()) != Ordering::Less)
                    && grows(exponent, k)
            }
        },
        Node::Func(Func::Exp, args) => args.iter().all(|a| grows(a, k)),
        _ => false,
    }
}

/// A term c * B(k)^(r*k) (or c * exp(r*k)) for which q(k) = |B(k)|^r is
/// non-increasing for k >= 1: then |term(k)| <= |c| * q(N)^k for k >= N
/// (the root test, with an explicit constant).
struct GeometricTail {
    /// The factors free of `k` (their product is c).
    constants: Vec<Expr>,
    /// None for exp(r*k), whose base is e.
    base: Option<Expr>,
    /// The numbers whose product is r (none for an exponent of plain k).
    rate: Vec<Expr>,
}

fn geometric_tail(term: &Expr, k: &Expr) -> Option<GeometricTail> {
    let (constants, power) = match term.node() {
        Node::Mul(args) => {
            let mut varying = args.iter().filter(|a| contains(a, k));
            let power = varying.next()?;
            if varying.next().is_some() {
                return None;
            }
            let constants = args.iter().filter(|a| !contains(a, k)).cloned().collect();
            (constants, power)
        }
        _ => (vec![], term),
    };
    let (base, exponent) = match power.node() {
        Node::Pow([base, exponent]) => (Some(base.clone()), exponent),
        Node::Func(Func::Exp, args) if args.len() == 1 => (None, &args[0]),
        _ => return None,
    };
    // The exponent is k times numbers (r is their product).
    let rate: Vec<Expr> = match exponent.node() {
        _ if exponent == k => vec![],
        Node::Mul(args)
            if args.iter().filter(|a| *a == k).count() == 1
                && args.iter().all(|a| a == k || a.as_number().is_some()) =>
        {
            args.iter().filter(|a| *a != k).cloned().collect()
        }
        _ => return None,
    };
    let negative = rate
        .iter()
        .filter_map(Expr::as_number)
        .filter(|n| n.is_negative())
        .count()
        % 2
        == 1;
    // q(k) = |B(k)|^r is non-increasing when B is constant, or when B grows
    // and r < 0.
    let monotone = match &base {
        None => true,
        Some(b) => !contains(b, k) || (negative && grows(b, k)),
    };
    monotone.then_some(GeometricTail {
        constants,
        base,
        rate,
    })
}

/// sum(term, (k, a, oo)) for a term with a geometric tail bound: the terms
/// below N, plus the tail |c| * q^N / (1 - q) folded into the radius, with N
/// doubled until the tail fits the precision's budget.
fn infinite_sum(
    f: &Expr,
    k: &Expr,
    a: &Expr,
    p: Precision,
    evaluate: &mut Evaluate<'_>,
) -> Result<Ball> {
    let tail = geometric_tail(f, k).ok_or(Failure::Unsupported(
        "infinite sum without a root-test tail bound (terms c*B(k)**(r*k))",
    ))?;
    let none = HashMap::new();
    let a = integer_limit(&evaluate(a, &none)?)?;
    let mut coefficient = Ball::integer(1)?;
    for factor in &tail.constants {
        coefficient = coefficient.mul(&evaluate(factor, &none)?, p)?;
    }
    let coefficient = coefficient.abs()?;
    let mut rate = Ball::integer(1)?;
    for factor in &tail.rate {
        rate = rate.mul(&evaluate(factor, &none)?, p)?;
    }
    let one = Ball::integer(1)?;
    let budget = Dyadic::new(1.into(), 4 - i64::from(p.bits()))?;
    let mut n = a.max(1);
    while n.saturating_sub(a) <= MAX_TERMS {
        let base = match &tail.base {
            Some(b) => evaluate(b, &HashMap::from([(k.clone(), Ball::integer(n)?)]))?,
            None => one.exp(p)?,
        };
        let log_q = base.abs()?.log(p)?.mul(&rate, p)?;
        let q = log_q.exp(p)?;
        if q.less_than(&one)? == Truth::True {
            let bound = coefficient
                .mul(&log_q.mul(&Ball::integer(n)?, p)?.exp(p)?, p)?
                .div(&one.sub(&q, p)?, p)?
                .bounds()?
                .1;
            if bound.compare(&budget)? != Ordering::Greater {
                let mut head = Ball::integer(0)?;
                for j in a..n {
                    let term = evaluate(f, &HashMap::from([(k.clone(), Ball::integer(j)?)]))?;
                    head = head.add(&term, p)?;
                }
                return widen(&head, &bound);
            }
        }
        n = n.saturating_mul(2);
    }
    Err(Failure::Unsupported(
        "infinite sum whose tail bound needs too many terms",
    ))
}
