//! Borel–Padé–Laplace model integration. The returned ball encloses the
//! integral of the rational model, **not** the summation/model error.
use num_bigint::BigInt;
use num_rational::BigRational as Q;
use num_traits::{One, Signed, Zero};
use bela_ball::{Ball, Precision};
use bela_core::{Compound, Context, Error, Expr, Func, Integer, Node, Result};
use bela_polys::domain::Dom;
use bela_polys_roots::dup_count_real_roots;

use super::pade::{Pade, approximant, qq};

pub fn borel_coefficients(coefficients: &[Q]) -> Vec<Q> {
    let mut fac = BigInt::one();
    coefficients
        .iter()
        .enumerate()
        .map(|(n, a)| {
            if n != 0 {
                fac *= n;
            }
            a / &fac
        })
        .collect()
}

fn unsupported(error: impl std::fmt::Debug) -> Error {
    Error::Unsupported(format!(
        "cannot enclose Borel–Padé–Laplace model: {error:?}"
    ))
}

fn polynomial(c: &Context, a: &[Q], x: &Expr) -> Result<Expr> {
    a.iter().rev().try_fold(c.zero(), |acc, a| {
        c.add([
            c.mul([acc, x.clone()])?,
            c.rational(
                Integer::from_big(a.numer().clone()),
                Integer::from_big(a.denom().clone()),
            )?,
        ])
    })
}

pub fn borel_pade_laplace(
    c: &Context,
    a: &[Q],
    at: &Q,
    m: usize,
    n: usize,
    bits: u32,
) -> Result<Ball> {
    let model = approximant(&borel_coefficients(a), m, n)?;
    rational_laplace(c, model, at, bits)
}

/// Enclose the Laplace integral of a rational transform on the positive ray.
/// Whether the transform is exact or an approximation is the caller's claim.
pub fn rational_laplace(c: &Context, model: Pade, at: &Q, bits: u32) -> Result<Ball> {
    if !(32..=192).contains(&bits) {
        return Err(Error::InvalidArgument(
            "Borel quadrature precision is outside its supported budget".into(),
        ));
    }
    let p = Precision::new(bits).map_err(unsupported)?;
    let scaled = |mut coeffs: Vec<Q>| {
        let mut weight = Q::one();
        for x in &mut coeffs {
            *x *= &weight;
            weight *= at;
        }
        while coeffs.last().is_some_and(Q::is_zero) {
            coeffs.pop();
        }
        coeffs
    };
    let a = scaled(model.numerator);
    let b = scaled(model.denominator);
    // A pole on the Laplace ray needs a lateral prescription. None is
    // implicit, even if the numerator has a nearby zero.
    if dup_count_real_roots(&qq(&b), &Dom::QQ, Some(&Q::zero()), None).map_err(unsupported)? != 0 {
        return Err(Error::Unsupported(
            "the Borel transform has a pole on the Laplace ray; a lateral prescription is required"
                .into(),
        ));
    }
    if a.is_empty() {
        return Ball::integer(0).map_err(unsupported);
    }
    let (lead, lower) = b
        .split_last()
        .expect("constant denominator normalizes to one");
    let negative_lead = lead.is_negative();
    let lead = lead.abs();
    let numerator = a.iter().map(Q::abs).sum::<Q>();
    let two = Q::from_integer(2.into());
    let bound_factor = &two * numerator / &lead;
    let degree = a.len().saturating_sub(b.len());
    let to_ball =
        |x: Q| Ball::rational(x.numer().clone(), x.denom().clone(), p).map_err(unsupported);
    // Beyond T, check that opposite-sign coefficients cannot cancel half
    // of the leading term. Every |q_j|/t^(d-j) decreases on this ray.
    // Then |p/q| <= 2 Σ|p_i|/|q_d| · t^k for t>=T>=1. Integrate e^-t t^k
    // exactly up to e^-T:
    // Γ(k+1,T) = e^-T [T^k + k T^(k-1) + ... + k!].
    let mut choice = None;
    for t in [32i64, 64, 128, 256, 512, 1024, 2048, 4096] {
        let t_exact = Q::from_integer(t.into());
        let cancellation = lower.iter().fold(Q::zero(), |mut acc, a| {
            if a.is_negative() != negative_lead {
                acc += a.abs();
            }
            acc / &t_exact
        });
        if &two * cancellation > lead {
            continue;
        }
        let t_ball = Ball::integer(t).map_err(unsupported)?;
        let mut gamma = Ball::integer(1).map_err(unsupported)?;
        let mut power = gamma.clone();
        for k in 1..=degree {
            power = power.mul(&t_ball, p).map_err(unsupported)?;
            gamma = gamma
                .mul(&Ball::integer(k as i64).map_err(unsupported)?, p)
                .map_err(unsupported)?
                .add(&power, p)
                .map_err(unsupported)?;
        }
        let tail = gamma
            .mul(&t_ball.neg().exp(p).map_err(unsupported)?, p)
            .map_err(unsupported)?
            .mul(&to_ball(bound_factor.clone())?, p)
            .map_err(unsupported)?
            .bounds()
            .map_err(unsupported)?
            .1;
        let cap = bela_ball::Dyadic::new(1.into(), -i64::from(bits - 8)).map_err(unsupported)?;
        if !tail.compare(&cap).map_err(unsupported)?.is_gt() {
            choice = Some((t, tail));
            break;
        }
    }
    let (t, tail) = choice.ok_or_else(|| {
        Error::Unsupported("could not bound the Borel–Laplace tail within its budget".into())
    })?;
    let u = c.real_dummy("borel");
    let f = c.mul([
        c.func_r(Func::Exp, vec![c.neg(&u)?])?,
        c.div(&polynomial(c, &a, &u)?, &polynomial(c, &b, &u)?)?,
    ])?;
    let integral = c.intern(Node::Compound(
        Compound::Integral,
        vec![f, c.tuple_(vec![u, c.zero(), c.int_(t)])].into(),
    ));
    let (lo, hi) = bela_ball_eval::evaluate_at(&integral, bits)
        .map_err(unsupported)?
        .bounds()
        .map_err(unsupported)?;
    Ball::from_bounds(
        lo.sub(&tail).map_err(unsupported)?,
        hi.add(&tail).map_err(unsupported)?,
    )
    .map_err(unsupported)
}

#[cfg(test)]
mod tests;
