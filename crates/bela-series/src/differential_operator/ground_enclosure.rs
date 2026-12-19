//! Ground-state certification for H = -D² + x² + g x⁴, g >= 0.
//! Floating-point trial selection is not part of the proof.
use bela_ball::{Ball, Dyadic, Precision};
use bela_core::{Error, Result};

type BResult<T> = bela_ball::Result<T>;

fn unsupported(e: bela_ball::Error) -> Error {
    Error::Unsupported(format!("could not enclose the quartic ground state: {e}"))
}

pub(super) fn ground(g: &Ball, digits: u32, p: Precision) -> Result<Ball> {
    let (lo, hi) = g.bounds().map_err(unsupported)?;
    let zero = Dyadic::integer(0).map_err(unsupported)?;
    if lo.compare(&zero).map_err(unsupported)?.is_lt() {
        return Err(Error::Unsupported(
            "quartic enclosure needs a nonnegative real coupling".into(),
        ));
    }
    if hi.is_zero() {
        return Ball::integer(1).map_err(unsupported);
    }
    let center = g.midpoint().round_f64();
    let mut best = None;
    for n in [8, 16, 32, 64] {
        let width = (1.0 + center * n as f64).cbrt();
        let Some(width) = Dyadic::from_f64(width).map(Ball::exact) else {
            continue;
        };
        let bands = bands(g, &width, n, p).map_err(unsupported)?;
        let trial_matrix: Vec<_> = bands
            .iter()
            .map(|r| r.each_ref().map(|x| x.midpoint().round_f64()))
            .collect();
        let Some(trial) = trial(&trial_matrix[..n]) else {
            continue;
        };
        if let Some(ball) = temple(g, &bands, &trial, p).map_err(unsupported)? {
            if bela_ball_eval::certified_decimal(&ball, digits).is_some_and(|d| d.digits == digits)
            {
                return Ok(ball);
            }
            if best
                .as_ref()
                .is_none_or(|b: &Ball| ball.radius().compare(b.radius()).is_ok_and(|o| o.is_lt()))
            {
                best = Some(ball);
            }
        }
    }
    best.ok_or_else(|| {
        Error::Unsupported(
            "could not prove the quartic Rayleigh quotient below the second eigenvalue".into(),
        )
    })
}

// Orthonormal Hermite states at width w, restricted to the even levels
// j=2i. x² connects j to j±2; x⁴ is its square. Keep two extra rows
// so that the residual includes the portion outside the trial space.
fn bands(g: &Ball, w: &Ball, n: usize, p: Precision) -> BResult<Vec<[Ball; 3]>> {
    let one = Ball::integer(1)?;
    let two_w = w.add(w, p)?;
    let shift = one.sub(&w.mul(w, p)?, p)?;
    let mut x2 = Vec::with_capacity(n + 3);
    for i in 0..n + 3 {
        let j = 2 * i as i64;
        x2.push([
            Ball::integer(2 * j + 1)?.div(&two_w, p)?,
            Ball::integer((j + 1) * (j + 2))?.sqrt(p)?.div(&two_w, p)?,
        ]);
    }
    (0..n + 2)
        .map(|i| {
            let [a, b] = &x2[i];
            let mut quad = a.mul(a, p)?.add(&b.mul(b, p)?, p)?;
            if i != 0 {
                let prev = &x2[i - 1][1];
                quad = quad.add(&prev.mul(prev, p)?, p)?;
            }
            let diag = Ball::integer(4 * i as i64 + 1)?
                .mul(w, p)?
                .add(&shift.mul(a, p)?, p)?
                .add(&g.mul(&quad, p)?, p)?;
            let near = shift
                .add(&g.mul(&a.add(&x2[i + 1][0], p)?, p)?, p)?
                .mul(b, p)?;
            let far = g.mul(&b.mul(&x2[i + 1][1], p)?, p)?;
            Ok([diag, near, far])
        })
        .collect()
}

// Approximate inverse iteration with a banded Cholesky factor. No asserted
// eigenpair, normalization or error estimate from this step is trusted.
fn trial(a: &[[f64; 3]]) -> Option<Vec<Ball>> {
    let n = a.len();
    let mut l = vec![[0.0; 3]; n];
    for i in 0..n {
        let far = if i >= 2 {
            a[i - 2][2] / l[i - 2][0]
        } else {
            0.0
        };
        let near = if i >= 1 {
            (a[i - 1][1] - far * l[i - 1][1]) / l[i - 1][0]
        } else {
            0.0
        };
        let d = (a[i][0] - 0.5 - near * near - far * far).sqrt();
        if !d.is_finite() || d <= 0.0 {
            return None;
        }
        l[i] = [d, near, far];
    }
    let mut v = vec![0.0; n];
    v[0] = 1.0;
    for _ in 0..40 {
        for i in 0..n {
            for k in 1..=2.min(i) {
                v[i] -= l[i][k] * v[i - k];
            }
            v[i] /= l[i][0];
        }
        for i in (0..n).rev() {
            for k in 1..=2.min(n - 1 - i) {
                v[i] -= l[i + k][k] * v[i + k];
            }
            v[i] /= l[i][0];
        }
        let norm = v.iter().map(|x| x * x).sum::<f64>().sqrt();
        if norm <= 0.0 || !norm.is_finite() {
            return None;
        }
        for x in &mut v {
            *x /= norm;
        }
    }
    v.into_iter()
        .map(|x| Dyadic::from_f64(x).map(Ball::exact))
        .collect()
}

fn temple(g: &Ball, a: &[[Ball; 3]], v: &[Ball], p: Precision) -> BResult<Option<Ball>> {
    let one = Ball::integer(1)?;
    let zero = Ball::integer(0)?;
    // H >= -D² + omega² x² - (omega²-1)²/(4g), by completing the
    // square in x². The min–max principle gives the lower bound on the
    // second eigenvalue on the FULL real line. omega=1 always works.
    let mut second = Ball::integer(3)?.bounds()?.0;
    let (g_lo, _) = g.bounds()?;
    if !g_lo.is_zero() {
        let scale = (3.0 * g_lo.round_f64()).cbrt().max(1.0);
        if let Some(w) = Dyadic::from_f64(scale).map(Ball::exact) {
            let delta = w.mul(&w, p)?.sub(&one, p)?;
            let offset = delta
                .mul(&delta, p)?
                .div(&Ball::integer(4)?.mul(g, p)?, p)?;
            let lower = Ball::integer(3)?.mul(&w, p)?.sub(&offset, p)?.bounds()?.0;
            if lower.compare(&second)?.is_gt() {
                second = lower;
            }
        }
    }
    let n = v.len();
    let mut hv = vec![zero.clone(); n + 2];
    for (i, x) in v.iter().enumerate() {
        hv[i] = hv[i].add(&a[i][0].mul(x, p)?, p)?;
        for k in 1..=2 {
            hv[i + k] = hv[i + k].add(&a[i][k].mul(x, p)?, p)?;
            if i + k < n {
                hv[i] = hv[i].add(&a[i][k].mul(&v[i + k], p)?, p)?;
            }
        }
    }
    let mut norm2 = zero.clone();
    let mut inner = zero.clone();
    for (x, hx) in v.iter().zip(&hv) {
        norm2 = norm2.add(&x.mul(x, p)?, p)?;
        inner = inner.add(&x.mul(hx, p)?, p)?;
    }
    let mean = inner.div(&norm2, p)?;
    let (_, upper) = mean.bounds()?;
    if !upper.compare(&second)?.is_lt() {
        return Ok(None);
    }
    let gap = Ball::exact(second).sub(&mean, p)?;
    let mut residual = zero;
    for (i, hx) in hv.iter().enumerate() {
        let r = if i < n {
            hx.sub(&mean.mul(&v[i], p)?, p)?
        } else {
            hx.clone()
        };
        let r = r.abs()?;
        residual = residual.add(&r.mul(&r, p)?, p)?;
    }
    // Rayleigh–Ritz: E0 <= mean. Temple with mean < second <= E1:
    // E0 >= mean - ||(H-mean)v||² / (||v||² * (second-mean)).
    let lower = mean
        .sub(&residual.div(&norm2.mul(&gap, p)?, p)?, p)?
        .bounds()?
        .0;
    let lower = if lower.compare(one.midpoint())?.is_lt() {
        one.midpoint().clone()
    } else {
        lower
    };
    Ok(Some(Ball::from_bounds(lower, upper)?))
}
