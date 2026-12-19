//! Numerical acceleration with outward rounding. The error indicator is
//! the distance between neighboring extrapolants, not a proof of any tail.
use bela_ball::{Ball, Dyadic, Precision};
use bela_ball_eval::{Failure, Result};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Method {
    Shanks,
    Richardson,
    Levin,
    Euler,
}

#[derive(Debug)]
pub struct Estimate {
    /// Enclosure of the computed extrapolant only.
    pub value: Ball,
    /// Heuristic change between adjacent extrapolants, rounded outward.
    pub error: Dyadic,
    /// False when the unchanged sample was more stable than the extrapolant.
    pub accelerated: bool,
}

/// Samples are consecutive `s_1, ..., s_N`. For Euler and Levin they
/// are partial sums. Richardson assumes an asymptotic scale in `1/n`.
/// Extrapolation neither establishes convergence nor regularizes divergence.
pub fn estimate(samples: &[Ball], method: Method, p: Precision) -> Result<Estimate> {
    let minimum = if method == Method::Levin { 6 } else { 5 };
    if !(minimum..=256).contains(&samples.len()) {
        return Err(Failure::InvalidOptions);
    }
    if samples[0].is_exact()
        && samples
            .iter()
            .all(|x| x.is_exact() && x.midpoint() == samples[0].midpoint())
    {
        return Ok(Estimate {
            value: samples[0].clone(),
            error: Dyadic::integer(0)?,
            accelerated: false,
        });
    }
    let previous_samples = &samples[..samples.len() - 1];
    let compare = |previous: &Ball, value: &Ball| -> Result<Dyadic> {
        Ok(value.sub(previous, p)?.abs()?.bounds()?.1)
    };
    if method == Method::Richardson {
        // Higher inverse-power order is not inherently better. In
        // particular it can amplify alternating geometric errors by n³.
        // Include the raw partial sum as a baseline and keep the most
        // stable order on adjacent cuts; disclose an unchanged sample.
        let mut best = Estimate {
            value: samples[samples.len() - 1].clone(),
            error: compare(&samples[samples.len() - 2], &samples[samples.len() - 1])?,
            accelerated: false,
        };
        for order in 1..=3 {
            let previous = richardson(previous_samples, order, p)?;
            let value = richardson(samples, order, p)?;
            let error = compare(&previous, &value)?;
            if error.compare(&best.error)?.is_lt() {
                best = Estimate {
                    value,
                    error,
                    accelerated: true,
                };
            }
        }
        return Ok(best);
    }
    let (previous, value) = match method {
        Method::Shanks => epsilon(samples, p)?,
        Method::Levin => (levin(previous_samples, p)?, levin(samples, p)?),
        Method::Euler => (euler(previous_samples, p)?, euler(samples, p)?),
        Method::Richardson => unreachable!(),
    };
    let error = compare(&previous, &value)?;
    Ok(Estimate {
        value,
        error,
        accelerated: true,
    })
}

fn epsilon(samples: &[Ball], p: Precision) -> Result<(Ball, Ball)> {
    let mut previous = vec![Ball::integer(0)?; samples.len()];
    let mut current = samples.to_vec();
    let select = |row: &[Ball]| (row[row.len() - 2].clone(), row[row.len() - 1].clone());
    let mut estimate = None;
    let one = Ball::integer(1)?;
    let max = (samples.len() - 2).min(10);
    for depth in 1..=max {
        let next = current
            .windows(2)
            .zip(previous.iter().skip(1))
            .map(|(ab, prev)| prev.add(&one.div(&ab[1].sub(&ab[0], p)?, p)?, p))
            .collect::<bela_ball::Result<Vec<_>>>();
        let Ok(next) = next else {
            break;
        };
        if depth % 2 == 0 {
            estimate = Some(select(&next));
        }
        previous = current;
        current = next;
    }
    estimate.ok_or(Failure::Unsupported("Wynn epsilon pivots include zero"))
}

fn richardson(samples: &[Ball], max_order: usize, p: Precision) -> Result<Ball> {
    let mut row = samples.to_vec();
    // Neville interpolation to h=0 with h_j=1/j. The integer form avoids
    // rounding node locations and uses only small exactly represented weights.
    let n = row.len();
    for order in 1..=max_order {
        for j in (order..n).rev() {
            let b = Ball::integer((j + 1) as i64)?;
            let a = Ball::integer((j + 1 - order) as i64)?;
            row[j] = row[j]
                .mul(&b, p)?
                .sub(&row[j - 1].mul(&a, p)?, p)?
                .div(&Ball::integer(order as i64)?, p)?;
        }
    }
    Ok(row.pop().expect("nonempty"))
}

fn levin(samples: &[Ball], p: Precision) -> Result<Ball> {
    // Levin u with remainder estimates omega_j = j * (s_{j+1}-s_j).
    // Apply the third finite difference to j²*s_j/omega_j and j²/omega_j.
    let mut num = Ball::integer(0)?;
    let mut den = Ball::integer(0)?;
    let start = samples.len() - 5;
    for (i, w) in [-1, 3, -3, 1].into_iter().enumerate() {
        let j = start + i;
        let weight =
            Ball::integer(w * (j as i64 + 1))?.div(&samples[j + 1].sub(&samples[j], p)?, p)?;
        num = num.add(&weight.mul(&samples[j], p)?, p)?;
        den = den.add(&weight, p)?;
    }
    Ok(num.div(&den, p)?)
}

fn euler(samples: &[Ball], p: Precision) -> Result<Ball> {
    let mut increments = samples
        .windows(2)
        .map(|ab| ab[1].sub(&ab[0], p))
        .collect::<bela_ball::Result<Vec<_>>>()?;
    for ab in increments.windows(2) {
        use bela_ball_eval::Sign::{Negative, Positive};
        if !matches!(
            (
                bela_ball_eval::ball_sign(&ab[0])?,
                bela_ball_eval::ball_sign(&ab[1])?
            ),
            (Negative, Positive) | (Positive, Negative)
        ) {
            return Err(Failure::Unsupported(
                "Euler acceleration needs alternating partial-sum increments",
            ));
        }
    }
    let half = Ball::exact(Dyadic::new(1.into(), -1)?);
    let mut weight = half.clone();
    let mut s = samples[0].clone();
    while let Some(first) = increments.first() {
        s = s.add(&first.mul(&weight, p)?, p)?;
        for j in 1..increments.len() {
            increments[j - 1] = increments[j - 1].add(&increments[j], p)?;
        }
        increments.pop();
        weight = weight.mul(&half, p)?;
    }
    Ok(s)
}

#[cfg(test)]
mod tests;
