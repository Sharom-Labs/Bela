//! Certified limits of moduli of quotients of finite geometric sums.
//!
//! On the real ray, each nonzero algebraic base satisfies
//! `|b^(kx+j)| = |b|^j * (|b|^k)^x`. If one term in a sum has strictly
//! greater growth than every other term, dividing by that term leaves
//! 1 plus a quantity tending to zero, regardless of the phases. In
//! particular the denominator is eventually nonzero. We do not combine
//! variable principal powers or infer equality from overlapping balls.

use std::cmp::Ordering;

use bela_ball::{Ball, ComplexBall, Precision};
use bela_ball_eval::{Sign, ball_sign, evaluate_complex_at};

use crate::expr::{Context, Expr, Func, Node, Special};

const BITS: u32 = 96;
const MAX_TERMS: usize = 8;
const MAX_FACTORS: usize = 8;
const MAX_EXPONENT: u64 = 32;

struct Term {
    amplitude: Expr,
    growth: Expr,
    enclosure: Ball,
}

pub(super) enum Decision {
    Value(Expr),
    Undecided,
}

// Do not round a constant while constructing the exact returned amplitude.
// The finite ball evaluator provides the separate nonzero certificate.
fn algebraic(e: &Expr, fuel: &mut usize) -> Option<()> {
    *fuel = fuel.checked_sub(1)?;
    match e.node() {
        Node::Number(n) if n.is_exact() => Some(()),
        Node::Special(Special::ImaginaryUnit) => Some(()),
        Node::Add(args) | Node::Mul(args) => args.iter().try_for_each(|a| algebraic(a, fuel)),
        Node::Pow([base, exp]) if exp.as_number().is_some_and(|n| n.is_exact()) => {
            algebraic(base, fuel)
        }
        _ => None,
    }
}

fn modulus(e: &Expr, p: Precision) -> Option<Ball> {
    let b = evaluate_complex_at(e, &[], BITS).ok()?.abs(p).ok()?;
    (ball_sign(&b).ok()? == Sign::Positive).then_some(b)
}

fn integer(e: &Expr) -> Option<i64> {
    let n = e.as_number()?.as_integer()?.to_i64()?;
    (n.unsigned_abs() <= MAX_EXPONENT).then_some(n)
}

fn term(c: &Context, value: &Expr, x: &Expr, p: Precision) -> Option<Term> {
    let factors = match value.node() {
        Node::Mul(factors) => factors.as_ref(),
        _ => std::slice::from_ref(value),
    };
    if factors.len() > MAX_FACTORS {
        return None;
    }
    let mut growth = Vec::new();
    let mut enclosure = Ball::integer(1).ok()?;
    let mut amplitude = Vec::new();
    for f in factors {
        if let Node::Pow([base, exp]) = f.node()
            && let Some(coeffs) = c.linear_coeffs(exp, std::slice::from_ref(x))
            && let [slope, shift] = coeffs.as_slice()
            && !slope.is_zero()
        {
            let (k, j) = (integer(slope)?, integer(shift)?);
            algebraic(base, &mut 128)?;
            let size = modulus(base, p)?;
            let multiplier = ComplexBall::real(size).ok()?.pow_integer(k, p).ok()?.re;
            enclosure = enclosure.mul(&multiplier, p).ok()?;
            let abs = c.func_r(Func::Abs, vec![base.clone()]).ok()?;
            growth.push(c.pow_r(&abs, &c.int(k)).ok()?);
            amplitude.push(c.pow_r(base, &c.int(j)).ok()?);
        } else {
            algebraic(f, &mut 128)?;
            amplitude.push(f.clone());
        }
    }
    let amplitude = c.mul_r(amplitude).ok()?;
    modulus(&amplitude, p)?;
    Some(Term {
        amplitude,
        growth: c.mul_r(growth).ok()?,
        enclosure,
    })
}

fn compare(a: &Term, b: &Term, p: Precision) -> Option<Ordering> {
    if a.growth == b.growth {
        return Some(Ordering::Equal);
    }
    match ball_sign(&a.enclosure.sub(&b.enclosure, p).ok()?).ok()? {
        Sign::Positive => Some(Ordering::Greater),
        Sign::Negative => Some(Ordering::Less),
        _ => None,
    }
}

fn terms(c: &Context, sum: &Expr, x: &Expr, p: Precision) -> Option<Vec<Term>> {
    let summands = match sum.node() {
        Node::Add(terms) => terms.as_ref(),
        _ => std::slice::from_ref(sum),
    };
    if summands.len() > MAX_TERMS {
        return None;
    }
    summands.iter().map(|t| term(c, t, x, p)).collect()
}

fn dominant(terms: &[Term], p: Precision) -> Option<&Term> {
    terms.iter().enumerate().find_map(|(i, a)| {
        terms
            .iter()
            .enumerate()
            .all(|(j, b)| i == j || compare(a, b, p) == Some(Ordering::Greater))
            .then_some(a)
    })
}

pub(super) fn limit(c: &Context, e: &Expr, x: &Expr) -> Option<Decision> {
    let (scale, abs) = match e.node() {
        Node::Func(Func::Abs, _) => (c.one(), e.clone()),
        Node::Mul(factors)
            if factors
                .iter()
                .any(|f| matches!(f.node(), Node::Func(Func::Abs, _))) =>
        {
            c.indep_mul(e, x)
        }
        _ => return None,
    };
    let Node::Func(Func::Abs, args) = abs.node() else {
        return None;
    };
    let Node::Mul(parts) = args[0].node() else {
        return None;
    };
    let [num, den] = parts.as_ref() else {
        return None;
    };
    let inverse = |e: &Expr| match e.node() {
        Node::Pow([d, exp]) if *exp == c.int(-1) && matches!(d.node(), Node::Add(_)) => {
            Some(d.clone())
        }
        _ => None,
    };
    let (num, den) = if let Some(d) = inverse(den) {
        (num, d)
    } else {
        (den, inverse(num)?)
    };
    let p = Precision::new(BITS).ok()?;
    // A positive exact scale covers normalizations pulled out of Abs, and
    // lets the zero and infinity conclusions keep their sign.
    if !scale.as_number().is_some_and(|n| n.is_exact())
        || !bela_core::assume::facts(&scale)
            .positive()
            .unwrap_or(false)
    {
        return None;
    }
    let (numerator, denominator) = (terms(c, num, x, p)?, terms(c, &den, x, p)?);
    let (Some(a), Some(b)) = (dominant(&numerator, p), dominant(&denominator, p)) else {
        // A tie within a sum can make the leading coefficient oscillate or
        // vanish. Don't let the real-axis Gruntz fallback guess at its phase.
        return Some(Decision::Undecided);
    };
    let value = match compare(a, b, p) {
        Some(Ordering::Less) => c.zero(),
        Some(Ordering::Greater) => c.oo(),
        Some(Ordering::Equal) => {
            let ratio = c.div_r(&a.amplitude, &b.amplitude).ok()?;
            let magnitude = c.func_r(Func::Abs, vec![ratio]).ok()?;
            c.mul_r(vec![scale, magnitude]).ok()?
        }
        None => return Some(Decision::Undecided),
    };
    Some(Decision::Value(value))
}
