//! Independent bounded rational Taylor coefficients. No calls to diff, limit,
//! expand or series. Analytic composition is admitted only at rational germs
//! we can construct exactly.
use crate::{Point, Verdict};
use num_rational::BigRational as Q;
use num_traits::{One, Signed, Zero};
use bela_core::{Compound, Expr, Func, Node, Number, Special};

const N: usize = 16;
type Jet = Vec<Q>;

pub(crate) fn rational(e: &Expr) -> Option<Q> {
    bounded(e.as_number()?.to_big_rational()?)
}
fn bounded(q: Q) -> Option<Q> {
    (q.numer().bits().max(q.denom().bits()) <= 1024).then_some(q)
}
fn q(n: i64) -> Q {
    Q::from_integer(n.into())
}
fn constant(value: Q) -> Jet {
    let mut out = vec![Q::zero(); N];
    out[0] = value;
    out
}
fn add(a: Jet, b: Jet) -> Option<Jet> {
    a.into_iter().zip(b).map(|(a, b)| bounded(a + b)).collect()
}
fn mul(a: &[Q], b: &[Q]) -> Option<Jet> {
    let mut out = constant(Q::zero());
    for (i, a) in a.iter().enumerate().filter(|(_, a)| !a.is_zero()) {
        for (j, b) in b
            .iter()
            .take(N - i)
            .enumerate()
            .filter(|(_, b)| !b.is_zero())
        {
            out[i + j] = bounded(&out[i + j] + a * b)?;
        }
    }
    Some(out)
}
fn inv(a: &[Q]) -> Option<Jet> {
    if a[0].is_zero() {
        return None;
    }
    let mut b = constant(bounded(a[0].recip())?);
    for n in 1..N {
        let mut acc = Q::zero();
        for i in 1..=n {
            acc = bounded(acc + &a[i] * &b[n - i])?;
        }
        b[n] = bounded(-acc / &a[0])?;
    }
    Some(b)
}
fn power(mut base: Jet, exponent: u32) -> Option<Jet> {
    let mut n = exponent;
    let mut out = constant(Q::one());
    while n > 0 {
        if n % 2 == 1 {
            out = mul(&out, &base)?;
        }
        n /= 2;
        if n > 0 {
            base = mul(&base, &base)?;
        }
    }
    Some(out)
}
fn exponent(e: &Expr) -> Option<i32> {
    let n = i32::try_from(e.as_number()?.as_integer()?.to_i64()?).ok()?;
    (n.unsigned_abs() <= 64).then_some(n)
}

// The optional degree is an upper bound for a full polynomial. None denotes
// an analytic germ only; it cannot be used as a finite polynomial witness.
fn jet(e: &Expr, x: &Expr, at: &Q, depth: u8, fuel: &mut usize) -> Option<(Jet, Option<usize>)> {
    if depth > 24 || *fuel == 0 {
        return None;
    }
    *fuel -= 1;
    let mut child = |e| jet(e, x, at, depth + 1, fuel);
    match e.node() {
        Node::Number(_) => Some((constant(rational(e)?), Some(0))),
        Node::Symbol(_) if e == x => {
            let mut out = constant(at.clone());
            out[1] = Q::one();
            Some((out, Some(1)))
        }
        Node::Add(args) | Node::Mul(args) => {
            let sum = matches!(e.node(), Node::Add(_));
            let mut out = constant(if sum { Q::zero() } else { Q::one() });
            let mut degree = Some(0usize);
            for a in args.iter() {
                let (v, d) = child(a)?;
                out = if sum { add(out, v)? } else { mul(&out, &v)? };
                degree = degree
                    .zip(d)
                    .map(|(a, b)| if sum { a.max(b) } else { a.saturating_add(b) });
            }
            Some((out, degree))
        }
        Node::Pow([base, n]) => {
            let n = exponent(n)?;
            let (mut v, d) = child(base)?;
            if n < 0 {
                v = inv(&v)?;
            }
            Some((
                power(v, n.unsigned_abs())?,
                d.filter(|_| n >= 0).map(|d| d.saturating_mul(n as usize)),
            ))
        }
        Node::Func(f @ (Func::Exp | Func::Sin | Func::Cos), args) if args.len() == 1 => {
            let (v, _) = child(&args[0])?;
            if !v[0].is_zero() {
                return None;
            }
            let mut term = constant(Q::one());
            let mut out = constant(Q::zero());
            for i in 0..N {
                let sign = match f {
                    Func::Exp => 1,
                    Func::Sin => [0, 1, 0, -1][i % 4],
                    _ => [1, 0, -1, 0][i % 4],
                };
                if sign != 0 {
                    out = add(out, term.iter().map(|c| c * q(sign)).collect())?;
                }
                if i + 1 < N {
                    term = mul(&term, &v)?;
                    for t in &mut term {
                        *t /= q(i as i64 + 1);
                    }
                }
            }
            Some((out, None))
        }
        _ => None,
    }
}
// A plain, complex or real symbol; declared domain facts (native symbols
// carry `complex` and `finite`) are read, not refused.
fn plain(x: &Expr) -> bool {
    crate::solutions::solving_domain(x).is_some() && bela_core::assume::commutes(x)
}
fn unknown() -> Verdict {
    Verdict::Unknown {
        reason: "outside bounded exact checker fragment",
    }
}
fn expr(like: &Expr, value: Q) -> Expr {
    like.context()
        .intern(Node::Number(Number::from_big_rational(value)))
}
pub(crate) fn equal(like: &Expr, expected: Q, actual: Q, method: &'static str) -> Verdict {
    if expected == actual {
        return Verdict::ProvenByExactCheck { method };
    }
    Verdict::Refuted {
        obligation: method,
        counterexample: Point {
            substitutions: vec![],
            left: expr(like, expected),
            right: expr(like, actual),
            bits: None,
            bounds: None,
        },
    }
}
fn same_coeffs(
    like: &Expr,
    expected: impl Iterator<Item = Q>,
    actual: impl Iterator<Item = Q>,
    method: &'static str,
) -> Verdict {
    for (a, b) in expected.zip(actual) {
        if a != b {
            return equal(like, a, b, method);
        }
    }
    Verdict::ProvenByExactCheck { method }
}

pub fn check_definite_integral(
    e: &Expr,
    x: &Expr,
    lo: &Expr,
    hi: &Expr,
    candidate: &Expr,
) -> Verdict {
    if !plain(x) || [e, lo, hi, candidate].iter().any(|a| !x.same_context(a)) {
        return unknown();
    }
    let (Some(lo), Some(hi), Some(claim)) = (rational(lo), rational(hi), rational(candidate))
    else {
        return unknown();
    };
    let Some((f, Some(d))) = jet(e, x, &Q::zero(), 0, &mut 256) else {
        return unknown();
    };
    if d >= N {
        return unknown();
    }
    let value = |at: &Q| {
        let mut acc = Q::zero();
        for (i, c) in f.iter().enumerate().take(d + 1).rev() {
            acc = bounded(acc * at + c / q(i as i64 + 1))?;
        }
        bounded(acc * at)
    };
    let Some(expected) = value(&hi)
        .zip(value(&lo))
        .and_then(|(hi, lo)| bounded(hi - lo))
    else {
        return unknown();
    };
    equal(e, expected, claim, "exact polynomial endpoint difference")
}

// Formal differentiation of a total, bounded grammar; unlike the producer it
// has no rewrite rules for branch cuts, piecewise expressions, or binders.
fn formal_derivative(e: &Expr, x: &Expr, depth: u8, fuel: &mut usize) -> Option<Expr> {
    if depth > 16 {
        return None;
    }
    *fuel = fuel.checked_sub(1)?;
    let ctx = x.context();
    let mut child = |e| formal_derivative(e, x, depth + 1, fuel);
    Some(match e.node() {
        Node::Number(_) => {
            rational(e)?;
            ctx.zero()
        }
        Node::Symbol(_) if plain(e) => {
            if e == x {
                ctx.one()
            } else {
                ctx.zero()
            }
        }
        Node::Add(args) => ctx
            .add(args.iter().map(child).collect::<Option<Vec<_>>>()?)
            .ok()?,
        Node::Mul(args) if args.len() <= 12 => {
            let mut terms = vec![];
            for (i, a) in args.iter().enumerate() {
                let d = child(a)?;
                if d == ctx.zero() {
                    continue;
                }
                let mut factors = args.to_vec();
                factors[i] = d;
                terms.push(ctx.mul(factors).ok()?);
            }
            ctx.add(terms).ok()?
        }
        Node::Pow([base, n]) => {
            let n = exponent(n)?;
            if !(1..=16).contains(&n) {
                return None;
            }
            let d = child(base)?;
            ctx.mul([
                ctx.integer(i64::from(n)),
                ctx.pow(base, &ctx.integer(i64::from(n - 1))).ok()?,
                d,
            ])
            .ok()?
        }
        Node::Func(f @ (Func::Sin | Func::Cos | Func::Exp), args) if args.len() == 1 => {
            let d = child(&args[0])?;
            let outer = match f {
                Func::Sin => ctx.func(Func::Cos, args).ok()?,
                Func::Cos => ctx
                    .mul([ctx.integer(-1), ctx.func(Func::Sin, args).ok()?])
                    .ok()?,
                _ => e.clone(),
            };
            ctx.mul([outer, d]).ok()?
        }
        _ => return None,
    })
}

pub(super) fn admits_entire_derivative(e: &Expr, x: &Expr) -> bool {
    plain(x) && x.same_context(e) && formal_derivative(e, x, 0, &mut 96).is_some()
}

pub fn check_diff(e: &Expr, x: &Expr, candidate: &Expr) -> Verdict {
    if !plain(x) || !x.same_context(e) || !x.same_context(candidate) {
        return unknown();
    }
    if let Some(expected) = formal_derivative(e, x, 0, &mut 96)
        && crate::check_exact_simplify(&expected, candidate)
    {
        return Verdict::ProvenByExactCheck {
            method: "independent formal derivative and exact normal form",
        };
    }
    let Some((f, Some(d))) = jet(e, x, &Q::zero(), 0, &mut 256) else {
        return unknown();
    };
    let Some((g, Some(k))) = jet(candidate, x, &Q::zero(), 0, &mut 256) else {
        return unknown();
    };
    if d >= N || k >= N {
        return unknown();
    }
    same_coeffs(
        e,
        f.into_iter()
            .skip(1)
            .enumerate()
            .map(|(i, c)| c * q(i as i64 + 1))
            .chain([Q::zero()]),
        g.into_iter(),
        "formal polynomial derivative coefficients",
    )
}

// Absolute Taylor-coefficient sum at radius r, not an estimate from
// evaluations. Submultiplicativity covers products. A reciprocal requires
// its nonconstant coefficient sum to be strictly below its constant term.
fn majorant(e: &Expr, x: &Expr, at: &Q, r: &Q, depth: u8, fuel: &mut usize) -> Option<(Q, Q)> {
    if depth > 24 {
        return None;
    }
    *fuel = fuel.checked_sub(1)?;
    let mut child = |arg| majorant(arg, x, at, r, depth + 1, fuel);
    let pair = match e.node() {
        Node::Number(_) => (rational(e)?, Q::zero()),
        Node::Symbol(_) if e == x => (at.clone(), r.clone()),
        Node::Add(xs) => {
            let mut a = Q::zero();
            let mut b = Q::zero();
            for arg in xs {
                let (c, d) = child(arg)?;
                a += c;
                b += d;
            }
            (a, b)
        }
        Node::Mul(xs) => {
            let mut a = Q::one();
            let mut b = Q::zero();
            for arg in xs {
                let (c, d) = child(arg)?;
                b = &b * (c.abs() + &d) + a.abs() * d;
                a *= c;
            }
            (a, b)
        }
        Node::Pow([base, n]) => {
            let n = exponent(n)?;
            let (mut a, mut b) = child(base)?;
            if n < 0 {
                let d = a.abs() - &b;
                if !d.is_positive() {
                    return None;
                }
                b /= a.abs() * d;
                a = a.recip();
            }
            let m = n.unsigned_abs() as i32;
            let norm = a.abs();
            ((a).pow(m), (&norm + &b).pow(m) - norm.pow(m))
        }
        Node::Func(f @ (Func::Exp | Func::Cos | Func::Sin), xs) if xs.len() == 1 => {
            let (a, b) = child(&xs[0])?;
            if !a.is_zero() || b >= Q::one() {
                return None;
            }
            (
                if *f == Func::Sin { Q::zero() } else { Q::one() },
                &b / (Q::one() - &b),
            )
        }
        _ => return None,
    };
    Some((bounded(pair.0)?, bounded(pair.1)?))
}
fn certified(method: &'static str, radius: Q, exponent: usize, bound: Q) -> Verdict {
    Verdict::AnalyticRemainder {
        method,
        radius: radius.to_string(),
        exponent,
        bound: bound.to_string(),
    }
}

fn polynomial_infinity(e: &Expr, x: &Expr, negative: bool, candidate: &Expr) -> Verdict {
    let Some((coeffs, Some(degree))) = jet(e, x, &Q::zero(), 0, &mut 256) else {
        return unknown();
    };
    if degree >= N {
        return unknown();
    }
    let Some(k) = coeffs.iter().rposition(|q| !q.is_zero()) else {
        return match rational(candidate) {
            Some(v) => equal(e, Q::zero(), v, "zero polynomial limit"),
            None => unknown(),
        };
    };
    if k == 0 {
        return match rational(candidate) {
            Some(v) => equal(e, coeffs[0].clone(), v, "constant polynomial limit"),
            None => unknown(),
        };
    }
    let lead = &coeffs[k];
    let lower: Q = coeffs[..k].iter().map(Signed::abs).sum();
    let radius = if lower.is_zero() {
        Q::one()
    } else {
        Q::one().min(lead.abs() / (q(2) * lower))
    };
    let expected = if lead.is_negative() ^ (negative && k % 2 == 1) {
        Special::NegativeInfinity
    } else {
        Special::Infinity
    };
    let method = "polynomial growth on reciprocal chart";
    if matches!(candidate.node(),Node::Special(s) if *s==expected) {
        return certified(method, radius, k, lead.abs() / q(2));
    }
    Verdict::Refuted {
        obligation: method,
        counterexample: Point {
            substitutions: vec![],
            left: e.context().intern(Node::Special(expected)),
            right: candidate.clone(),
            bits: None,
            bounds: None,
        },
    }
}

pub fn check_limit(e: &Expr, x: &Expr, at: &Expr, dir: &str, candidate: &Expr) -> Verdict {
    if !plain(x)
        || !matches!(dir, "+" | "-" | "+-")
        || [e, at, candidate].iter().any(|a| !a.same_context(x))
    {
        return unknown();
    }
    if let Node::Special(s @ (Special::Infinity | Special::NegativeInfinity)) = at.node() {
        return polynomial_infinity(e, x, *s == Special::NegativeInfinity, candidate);
    }
    let Some(at) = rational(at) else {
        return unknown();
    };
    // Factor only explicit outer negative powers into the denominator. Inner
    // poles are declined unless their denominator is nonzero at the center.
    let factors = if let Node::Mul(args) = e.node() {
        args.as_ref()
    } else {
        std::slice::from_ref(e)
    };
    let mut numerator = constant(Q::one());
    let mut denominator = constant(Q::one());
    let mut fuel = 256;
    for f in factors {
        let result = if let Node::Pow([base, n]) = f.node()
            && let Some(k) = exponent(n)
            && k < 0
        {
            jet(base, x, &at, 0, &mut fuel)
                .and_then(|(v, _)| power(v, k.unsigned_abs()))
                .and_then(|v| mul(&denominator, &v))
                .map(|v| denominator = v)
        } else {
            jet(f, x, &at, 0, &mut fuel)
                .and_then(|(v, _)| mul(&numerator, &v))
                .map(|v| numerator = v)
        };
        if result.is_none() {
            return unknown();
        }
    }
    let Some((k, d)) = denominator.iter().enumerate().find(|(_, c)| !c.is_zero()) else {
        return unknown();
    };
    let proof = (1..=16).find_map(|i| {
        let r = q(2).pow(-i);
        let mut nm = Q::one();
        let mut dm = Q::one();
        let mut fuel = 256;
        for f in factors {
            if let Node::Pow([base, n]) = f.node()
                && let Some(k) = exponent(n)
                && k < 0
            {
                let (a, b) = majorant(base, x, &at, &r, 0, &mut fuel)?;
                dm = bounded(dm * (a.abs() + b).pow(-k))?;
            } else {
                let (a, b) = majorant(f, x, &at, &r, 0, &mut fuel)?;
                nm = bounded(nm * (a.abs() + b))?;
            }
        }
        let tail = &dm / r.pow(k as i32 + 1);
        let radius = if tail.is_zero() {
            r.clone()
        } else {
            r.clone().min(d.abs() / (q(2) * tail))
        };
        Some((r, radius, nm, dm))
    });
    let Some((r, radius, nm, dm)) = proof else {
        return unknown();
    };
    // The leading denominator dominates the certified tail on radius.
    // C's directed Laurent certificate: the first nonzero quotient term
    // fixes the sign of an unbounded limit, including parity on the left.
    if let Some((j, c)) = numerator[..k]
        .iter()
        .enumerate()
        .find(|(_, c)| !c.is_zero())
    {
        let odd = (k - j) % 2 == 1;
        if dir == "+-" && odd {
            return unknown();
        }
        let negative = (c.is_negative() != d.is_negative()) ^ (dir == "-" && odd);
        let infinity = if negative {
            Special::NegativeInfinity
        } else {
            Special::Infinity
        };
        let method = "directed leading Laurent pole";
        return if matches!(candidate.node(), Node::Special(s) if *s == infinity) {
            let j = numerator
                .iter()
                .position(|v| !v.is_zero())
                .expect("leading pole");
            let tail = nm / r.pow(j as i32 + 1);
            let radius = if tail.is_zero() {
                radius
            } else {
                radius.min(c.abs() / (q(2) * tail))
            };
            // |h|^(k-j) |N/D| is bounded below by this positive constant.
            certified(method, radius, k - j, c.abs() / (q(3) * d.abs()))
        } else {
            Verdict::Refuted {
                obligation: method,
                counterexample: Point {
                    substitutions: vec![],
                    left: e.context().intern(Node::Special(infinity)),
                    right: candidate.clone(),
                    bits: None,
                    bounds: None,
                },
            }
        };
    }
    let Some(claim) = rational(candidate) else {
        return unknown();
    };
    let expected = &numerator[k] / d;
    let method = "certified rational Taylor quotient remainder";
    if expected != claim {
        return equal(e, expected, claim, method);
    }
    // Cross-multiplied residual has its first k+1 coefficients zero.
    certified(
        method,
        radius,
        1,
        q(2) * (nm + claim.abs() * dm) / (d.abs() * r.pow(k as i32 + 1)),
    )
}

pub fn check_series(e: &Expr, x: &Expr, point: &Expr, n: i64, candidate: &Expr) -> Verdict {
    use bela_core::build::expr_series_support::{order_expr, order_vp};
    if !plain(x)
        || !(1..=12).contains(&n)
        || [e, point, candidate].iter().any(|a| !x.same_context(a))
    {
        return unknown();
    }
    let Some(at) = rational(point) else {
        return unknown();
    };
    let Some((f, fd)) = jet(e, x, &at, 0, &mut 256) else {
        return unknown();
    };
    let terms = if let Node::Add(args) = candidate.node() {
        args.as_ref()
    } else {
        std::slice::from_ref(candidate)
    };
    let mut g = constant(Q::zero());
    let mut order = false;
    let mut fuel = 256;
    for t in terms {
        if matches!(t.node(), Node::Compound(Compound::Order, _)) {
            if order
                || t.args().len() != 2
                || t.args()[1].args().len() != 2
                || order_vp(t).as_slice() != [(x.clone(), point.clone())]
            {
                return unknown();
            }
            let Ok(oe) = order_expr(t) else {
                return unknown();
            };
            let Some((o, Some(d))) = jet(oe, x, &at, 0, &mut fuel) else {
                return unknown();
            };
            if d >= N || o.iter().position(|a| !a.is_zero()) != Some(n as usize) {
                return unknown();
            }
            order = true;
        } else {
            let Some((t, Some(d))) = jet(t, x, &at, 0, &mut fuel) else {
                return unknown();
            };
            if d >= N {
                return unknown();
            }
            let Some(sum) = add(g, t) else {
                return unknown();
            };
            g = sum;
        }
    }
    let n = n as usize;
    if g[n..].iter().any(|c| !c.is_zero()) {
        return unknown();
    }
    if !order && !fd.is_some_and(|d| d < n) {
        return unknown();
    }
    let cmp = same_coeffs(
        e,
        f.into_iter().take(n),
        g.into_iter().take(n),
        "vanishing Taylor truncation residual",
    );
    if !matches!(cmp, Verdict::ProvenByExactCheck { .. }) {
        return cmp;
    }
    (1..=16)
        .find_map(|i| {
            let r = q(2).pow(-i);
            let (a, b) = majorant(e, x, &at, &r, 0, &mut 256)?;
            Some(certified(
                "certified local Taylor remainder",
                r.clone(),
                n,
                (a.abs() + b) / r.pow(n as i32),
            ))
        })
        .unwrap_or_else(unknown)
}

#[cfg(test)]
#[path = "local/coverage_audit.rs"]
mod coverage_audit;
