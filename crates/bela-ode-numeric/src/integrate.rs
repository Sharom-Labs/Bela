//! One adaptive pass over `[t0, t1]` (forwards), with the switch from the
//! explicit to the implicit method when the problem is detected to be stiff.
use bela_core::{Error, Result};

use crate::Method;
use crate::dense::{Kind, Segment};
use crate::dopri::Dopri;
use crate::rosenbrock::Rosenbrock;
use crate::system::{Rhs, not_finite};

/// Hairer's DOPRI5 test: `h ρ` above this bound on 15 accepted steps
/// (without 6 consecutive steps below it in between) means stiff.
const STIFF_BOUND: f64 = 3.25;
const STIFF_STEPS: usize = 15;
const NONSTIFF_RESET: usize = 6;

pub(crate) struct Pass {
    pub segments: Vec<Segment>,
    /// Where the explicit method handed over to the implicit one.
    pub switched_at: Option<f64>,
    /// Where stiffness was detected without switching (`Method::Explicit`).
    pub detected_at: Option<f64>,
    pub accepted: usize,
    pub rejected: usize,
}

/// How long a step may be: at most `step`, and shorter in proportion to the
/// distance from any of `foci` (sorted), where a feature of unknown width
/// was seen.
pub(crate) struct Cap<'a> {
    pub step: f64,
    pub foci: Vec<f64>,
    pub peaks: &'a [(f64, f64)],
    pub direction: f64,
    pub peak_step: f64,
}

impl Cap<'_> {
    fn at(&self, t: f64) -> f64 {
        /// The shortest cap, right at a focus, as a share of `step`.
        const FINEST: f64 = 1.0 / 256.0;
        let i = self.foci.partition_point(|&focus| focus < t);
        let near = self.foci[i.saturating_sub(1)..].iter().take(2);
        let cap = near
            .map(|focus| (0.25 * (focus - t).abs()).max(FINEST * self.step))
            .fold(self.step, f64::min);
        // Once within two widths, every pass takes several steps per width,
        // even when both endpoint samples would underflow to zero.
        self.peaks.iter().fold(cap, |cap, &(center, width)| {
            let distance = (self.direction * center - t).abs();
            let approach = 0.25 * (distance - 2.0 * width);
            cap.min(approach.max(self.peak_step * width))
        })
    }
}

struct Scale {
    tolerance: f64,
}

impl Scale {
    /// The RMS of `error` relative to `tol (1 + max(|y0|, |y1|))`.
    fn norm(&self, error: &[f64], y0: &[f64], y1: &[f64]) -> f64 {
        let n = error.len().max(1) as f64;
        let sum: f64 = error
            .iter()
            .zip(y0.iter().zip(y1))
            .map(|(e, (a, b))| {
                let sc = self.tolerance * (1.0 + a.abs().max(b.abs()));
                (e / sc).powi(2)
            })
            .sum();
        (sum / n).sqrt()
    }
}

fn initial_step(
    f: &dyn Rhs,
    scale: &Scale,
    t0: f64,
    y0: &[f64],
    f0: &[f64],
    span: f64,
) -> Result<f64> {
    let d0 = scale.norm(y0, y0, y0);
    let d1 = scale.norm(f0, y0, y0);
    let h0 = if d0 < 1e-5 || d1 < 1e-5 {
        1e-6
    } else {
        0.01 * d0 / d1
    }
    .min(span);
    let y1: Vec<f64> = y0.iter().zip(f0).map(|(y, f)| y + h0 * f).collect();
    let mut f1 = vec![0.0; y0.len()];
    f.eval(t0 + h0, &y1, &mut f1)?;
    let diff: Vec<f64> = f1.iter().zip(f0).map(|(a, b)| a - b).collect();
    let d2 = scale.norm(&diff, y0, y0) / h0;
    if !d2.is_finite() {
        return Ok(h0);
    }
    let big = d1.max(d2);
    let h1 = if big <= 1e-15 {
        (h0 * 1e-3).max(1e-6)
    } else {
        (0.01 / big).powf(0.2)
    };
    Ok((100.0 * h0).min(h1).min(span))
}

fn finite(v: &[f64]) -> bool {
    v.iter().all(|x| x.is_finite())
}

/// Integrate `y' = f(t, y)` from `(t0, y0)` to `t1 > t0`.
// The settings are plain scalars of one pass; a struct would only rename them.
#[allow(clippy::too_many_arguments)]
pub(crate) fn integrate(
    f: &dyn Rhs,
    t0: f64,
    t1: f64,
    y0: &[f64],
    tolerance: f64,
    max_steps: usize,
    cap: &Cap,
    method: Method,
) -> Result<Pass> {
    let n = f.dim();
    let scale = Scale { tolerance };
    let mut y = y0.to_vec();
    let mut f0 = vec![0.0; n];
    f.eval(t0, &y, &mut f0)?;
    if !finite(&f0) {
        return Err(not_finite(t0));
    }
    let mut pass = Pass {
        segments: Vec::new(),
        switched_at: None,
        detected_at: None,
        accepted: 0,
        rejected: 0,
    };
    let mut h = initial_step(f, &scale, t0, &y, &f0, (t1 - t0).min(cap.at(t0)))?;
    let (mut dopri, mut rosenbrock) = (Dopri::new(n), Rosenbrock::new(n));
    let (mut stiff, mut nonstiff) = (0usize, 0usize);
    let mut implicit = method == Method::Implicit;
    let mut jacobian_current = false;
    let mut after_reject = false;
    let mut t = t0;
    while t < t1 {
        if pass.accepted + pass.rejected >= max_steps {
            return Err(Error::InvalidArgument(format!(
                "numeric_solution needed more than {max_steps} steps by t = {t}"
            )));
        }
        h = h.min(cap.at(t));
        let last = t + h >= t1 || t + 1.01 * h >= t1;
        if last {
            h = t1 - t;
        }
        if !(h > 16.0 * f64::EPSILON * t.abs().max(f64::MIN_POSITIVE)) {
            return Err(Error::InvalidArgument(format!(
                "numeric_solution step size underflow at t = {t} (a singularity?)"
            )));
        }
        let (error, order) = if implicit {
            if !jacobian_current {
                rosenbrock.prepare(f, t, &y, &f0)?;
                jacobian_current = true;
            }
            if !rosenbrock.step(f, t, &y, &f0, h)? {
                h *= 0.25;
                pass.rejected += 1;
                continue;
            }
            let ok = finite(&rosenbrock.y1) && finite(&rosenbrock.f2);
            (
                ok.then(|| scale.norm(&rosenbrock.error, &y, &rosenbrock.y1)),
                3.0,
            )
        } else {
            dopri.k[0].copy_from_slice(&f0);
            let indicator = dopri.step(f, t, &y, h)?;
            let ok = finite(&dopri.y1) && finite(&dopri.k[6]);
            let error = ok.then(|| scale.norm(&dopri.error, &y, &dopri.y1));
            if error.is_some_and(|e| e <= 1.0) {
                if indicator > STIFF_BOUND {
                    nonstiff = 0;
                    stiff += 1;
                } else {
                    nonstiff += 1;
                    if nonstiff == NONSTIFF_RESET {
                        stiff = 0;
                    }
                }
            }
            (error, 5.0)
        };
        let Some(error) = error.filter(|e| e.is_finite()) else {
            h *= 0.25;
            pass.rejected += 1;
            after_reject = true;
            continue;
        };
        let factor =
            (0.9 * error.powf(-1.0 / order)).clamp(0.2, if after_reject { 1.0 } else { 5.0 });
        if error > 1.0 {
            h *= factor;
            pass.rejected += 1;
            after_reject = true;
            continue;
        }
        let (coefficients, kind) = if implicit {
            (rosenbrock.dense(&y, h), Kind::Rosenbrock)
        } else {
            (dopri.dense(&y, h), Kind::Dopri)
        };
        pass.segments.push(Segment {
            t,
            h,
            kind,
            coefficients,
        });
        if implicit {
            y.copy_from_slice(&rosenbrock.y1);
            f0.copy_from_slice(&rosenbrock.f2);
            jacobian_current = false;
        } else {
            y.copy_from_slice(&dopri.y1);
            f0.copy_from_slice(&dopri.k[6]);
        }
        t = if last { t1 } else { t + h };
        pass.accepted += 1;
        after_reject = false;
        h *= factor;
        if !implicit && stiff >= STIFF_STEPS {
            if method == Method::Auto {
                implicit = true;
                pass.switched_at = Some(t);
            } else if pass.detected_at.is_none() {
                pass.detected_at = Some(t);
            }
        }
    }
    Ok(pass)
}
