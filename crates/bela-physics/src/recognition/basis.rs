use super::{Ball, BigInt, Dyadic, Precision, Q, Result, decimal};
use crate::constants::{DEFAULT_EDITION, lookup};

pub(super) fn pressure_ratio() -> Result<Option<(String, &'static str, Q)>> {
    let (Some(a), Some(b)) = (
        lookup(DEFAULT_EDITION, "standard atmosphere"),
        lookup(DEFAULT_EDITION, "standard-state pressure"),
    ) else {
        return Ok(None);
    };
    if a.unit != b.unit || a.unit.is_empty() || !a.exact || !b.exact || a.truncated || b.truncated {
        return Ok(None);
    }
    Ok(Some((
        "CODATA(standard atmosphere)/CODATA(standard-state pressure)".into(),
        DEFAULT_EDITION,
        decimal(a.value)?.0 / decimal(b.value)?.0,
    )))
}

type Proposal = (String, u32, Ball);

pub(super) fn algebraic(p: Precision) -> Result<Vec<Proposal>> {
    let roots = [2, 3, 5, 6, 7, 10, 11, 13]
        .map(|d| Ok::<_, bela_ball::Error>((d, Ball::integer(d)?.sqrt(p)?)))
        .into_iter()
        .collect::<std::result::Result<Vec<_>, _>>()?;
    let two = Ball::integer(2)?;
    let mut out = Vec::new();
    for (i, (d, root)) in roots.iter().enumerate() {
        out.push((format!("sqrt({d})"), 10, root.clone()));
        out.push((format!("-sqrt({d})"), 11, root.neg()));
        for a in [-3, -2, -1, 1, 2, 3] {
            let value = root.add(&Ball::integer(a)?, p)?.div(&two, p)?;
            out.push((format!("({a}+sqrt({d}))/2"), 15, value.clone()));
            out.push((format!("-({a}+sqrt({d}))/2"), 16, value.neg()));
        }
        for (e, other) in &roots[i + 1..] {
            let sum = root.add(other, p)?;
            out.push((format!("sqrt({d})+sqrt({e})"), 17, sum.clone()));
            out.push((format!("-(sqrt({d})+sqrt({e}))"), 18, sum.neg()));
            let difference = other.sub(root, p)?;
            out.push((format!("sqrt({e})-sqrt({d})"), 18, difference.clone()));
            out.push((format!("sqrt({d})-sqrt({e})"), 18, difference.neg()));
        }
    }
    Ok(out)
}

fn error_ball(binary_exponent: i64) -> bela_ball::Result<Ball> {
    Ball::new(Dyadic::integer(0)?, Dyadic::new(1.into(), binary_exponent)?)
}

/// Apéry's alternating ζ(3) series, 5/2 Σ (-1)^(k−1)/(k³ binom(2k,k)).
/// The terms decrease and binom(2k,k) >= 2^k, so after n terms the
/// scaled omitted tail is bounded by 2^(1−n).
fn zeta3(p: Precision) -> bela_ball::Result<Ball> {
    let n = p.bits() + 4;
    let mut sum = Ball::integer(0)?;
    let mut binomial = BigInt::from(1);
    for k in 1..=n {
        binomial = binomial * (4 * k - 2) / k;
        let denominator = &binomial * BigInt::from(k).pow(3);
        let term = Ball::rational(
            if k % 2 == 1 { 1.into() } else { (-1).into() },
            denominator,
            p,
        )?;
        sum = sum.add(&term, p)?;
    }
    sum.mul(&Ball::rational(5.into(), 2.into(), p)?, p)?
        .add(&error_ball(1 - i64::from(n))?, p)
}

/// Euler transform of the alternating odd reciprocal squares. The kth
/// forward difference is ∫₀¹(−log t)(1−t²)^k dt, hence lies in [0, 1].
/// The unused weights sum to 2^-n. Extra working bits bound cancellation
/// during the difference table; all intermediate roundoff remains enclosed.
fn catalan(p: Precision) -> bela_ball::Result<Ball> {
    let n = p.bits() + 4;
    let work = Precision::new(n * 2 + 16)?;
    let mut row = (0..n)
        .map(|k| Ball::rational(1.into(), BigInt::from(2 * k + 1).pow(2), work))
        .collect::<bela_ball::Result<Vec<_>>>()?;
    let mut sum = Ball::integer(0)?;
    for k in 0..n {
        let weight = Ball::exact(Dyadic::new(1.into(), -i64::from(k + 1))?);
        sum = sum.add(&row[0].mul(&weight, work)?, work)?;
        row = row
            .windows(2)
            .map(|pair| pair[0].sub(&pair[1], work))
            .collect::<bela_ball::Result<Vec<_>>>()?;
    }
    sum.add(&error_ball(-i64::from(n))?, p)
}

pub(super) fn transcendental(p: Precision) -> Result<[(&'static str, Ball); 7]> {
    let pi = Ball::pi(p)?;
    Ok([
        ("pi**2", pi.mul(&pi, p)?),
        ("pi", pi),
        ("E", Ball::integer(1)?.exp(p)?),
        ("log(2)", Ball::integer(2)?.log(p)?),
        ("log(3)", Ball::integer(3)?.log(p)?),
        ("zeta(3)", zeta3(p)?),
        ("Catalan", catalan(p)?),
    ])
}
