//! A dense numeric solution over an interval, with its global error estimate.
use bela_core::{Error, Result};

use crate::Options;
use crate::dense::Segment;
use crate::integrate::{Cap, Pass, integrate};
use crate::system::{Reversed, Rhs};

/// How much tighter the returned pass is than the requested tolerance.
const REFINEMENT: f64 = 10.0;
/// The reported estimate is this multiple of the observed difference.
const SAFETY: f64 = 2.0;
/// A returned pass with a step longer than `span / PROBE_STEPS` is checked
/// against a pass with steps capped there (features much narrower than
/// that can still be missed by every pass).
const PROBE_STEPS: f64 = 1024.0;

#[derive(Debug)]
pub struct Solution {
    /// The interval, in increasing order.
    pub domain: (f64, f64),
    /// The initial point (one end of the interval).
    pub start: f64,
    n: usize,
    reversed: bool,
    segments: Vec<Segment>,
    /// Per component: a multiple of the largest observed difference
    /// between passes, or a rounding floor. This is not a certified bound:
    /// an unrecognized feature can fall between both passes' samples.
    pub error_estimate: Vec<f64>,
    /// Where the integrator switched to the implicit method (stiffness).
    pub switched_at: Option<f64>,
    /// Where stiffness was detected without the returned pass switching:
    /// switching was not allowed, or only the tolerance-check pass switched.
    pub detected_at: Option<f64>,
    /// The implicit method ran from the start (`Method::Implicit`).
    pub implicit: bool,
    /// Accepted steps of the returned pass.
    pub steps: usize,
}

impl Solution {
    pub fn dim(&self) -> usize {
        self.n
    }

    /// The state at `t`. Fails outside the domain.
    pub fn evaluate(&self, t: f64) -> Result<Vec<f64>> {
        let (a, b) = self.domain;
        if !(a <= t && t <= b) {
            return Err(Error::InvalidArgument(format!(
                "OutsideDomainError: t = {t} is outside the domain [{a}, {b}] of the numeric solution"
            )));
        }
        let mut out = vec![0.0; self.n];
        value(&self.segments, if self.reversed { -t } else { t }, &mut out);
        Ok(out)
    }
}

fn value(segments: &[Segment], s: f64, out: &mut [f64]) {
    let i = segments.partition_point(|seg| seg.t <= s).saturating_sub(1);
    segments[i].value(s, out);
}

/// [`value`] at a non-decreasing sequence of points, without searching.
struct Cursor<'a> {
    segments: &'a [Segment],
}

impl Cursor<'_> {
    fn value(&mut self, s: f64, out: &mut [f64]) {
        while let [_, next, ..] = self.segments
            && next.t <= s
        {
            self.segments = &self.segments[1..];
        }
        self.segments[0].value(s, out);
    }
}

fn pass(
    f: &dyn Rhs,
    start: f64,
    end: f64,
    y0: &[f64],
    tolerance: f64,
    cap: &Cap,
    options: &Options,
) -> Result<Pass> {
    if start <= end {
        integrate(
            f,
            start,
            end,
            y0,
            tolerance,
            options.max_steps,
            cap,
            options.method,
        )
    } else {
        integrate(
            &Reversed(f),
            -start,
            -end,
            y0,
            tolerance,
            options.max_steps,
            cap,
            options.method,
        )
    }
}

/// Per component: the largest difference between `fine` and `other`, and the
/// largest magnitude of `fine`, sampled at both passes' steps.
fn gaps(fine: &Pass, other: &Pass, n: usize) -> (Vec<f64>, Vec<f64>) {
    let mut magnitude = vec![0.0f64; n];
    let mut difference = vec![0.0f64; n];
    let (mut a, mut b) = (vec![0.0; n], vec![0.0; n]);
    let mut compare = |points: &mut dyn Iterator<Item = f64>| {
        let mut fine = Cursor {
            segments: &fine.segments,
        };
        let mut other = Cursor {
            segments: &other.segments,
        };
        for s in points {
            fine.value(s, &mut a);
            other.value(s, &mut b);
            let maxima = magnitude.iter_mut().zip(&mut difference);
            for ((magnitude, difference), (a, b)) in maxima.zip(a.iter().zip(&b)) {
                *magnitude = magnitude.max(a.abs());
                *difference = difference.max((a - b).abs());
            }
        }
    };
    let at = |seg: &Segment, part: f64| seg.t + part * seg.h;
    let halves = |seg| [0.0, 0.5].map(|part| at(seg, part));
    compare(&mut fine.segments.iter().flat_map(halves));
    let quarters = |seg| [0.25, 0.5, 0.75, 1.0].map(|part| at(seg, part));
    compare(&mut other.segments.iter().flat_map(quarters));
    (difference, magnitude)
}

/// The returned pass, ten times tighter than `coarse` with at most half its
/// average step (and shorter ones around `foci`, as in [`Cap`]), and its
/// error estimate from the gap between the two.
fn refine(
    f: &dyn Rhs,
    start: f64,
    end: f64,
    y0: &[f64],
    coarse: &Pass,
    foci: Vec<f64>,
    options: &Options,
) -> Result<(Pass, Vec<f64>)> {
    // When the interval, not the tolerance, limits the coarse steps, a
    // tighter tolerance alone would repeat them: also halve the average.
    let cap = Cap {
        step: (end - start).abs() / (2 * coarse.accepted) as f64,
        foci,
        peaks: f.quadratic_peaks(),
        direction: if start <= end { 1.0 } else { -1.0 },
        peak_step: 1.0 / 16.0,
    };
    let fine = pass(
        f,
        start,
        end,
        y0,
        options.tolerance / REFINEMENT,
        &cap,
        options,
    )?;
    let (difference, magnitude) = gaps(&fine, coarse, f.dim());
    let rounding = 8.0 * f64::EPSILON * (fine.accepted as f64).sqrt();
    let error_estimate: Vec<f64> = difference
        .iter()
        .zip(&magnitude)
        .map(|(d, m)| (SAFETY * d).max(rounding * m.max(f64::MIN_POSITIVE)))
        .collect();
    Ok((fine, error_estimate))
}

/// Gauss–Legendre nodes and weights on `[0, 1]`.
const GAUSS_3: [(f64, f64); 3] = [
    (0.11270166537925831, 0.2777777777777778),
    (0.5, 0.4444444444444444),
    (0.8872983346207417, 0.2777777777777778),
];
const GAUSS_5: [(f64, f64); 5] = [
    (0.046910077030668004, 0.11846344252809454),
    (0.23076534494715845, 0.23931433524968324),
    (0.5, 0.28444444444444444),
    (0.7692346550528415, 0.23931433524968324),
    (0.953089922969332, 0.11846344252809454),
];
const GAUSS_7: [(f64, f64); 7] = [
    (0.025446043828620736, 0.06474248308443485),
    (0.12923440720030277, 0.13985269574463832),
    (0.2970774243113014, 0.19091502525255946),
    (0.5, 0.2089795918367347),
    (0.7029225756886985, 0.19091502525255946),
    (0.8707655927996972, 0.13985269574463832),
    (0.9745539561713793, 0.06474248308443485),
];

/// Whether a step longer than `cell` may have stepped over a feature of the
/// right-hand side: along each such step, integrate `f(s, y(s))` for the
/// returned `y` by three-point Gauss quadrature on pieces of at most `cell`
/// and compare with the step's own change of `y`. A right-hand side that
/// fails there (a singularity between the stages) counts as one too.
///
/// None when nothing was stepped over; otherwise where (sorted): the samples
/// of `f` that stand out most on the steps that disagree most, if known.
///
/// The returned `y` is a polynomial of degree at most four along a step. When
/// `f` is a polynomial of low degree, so is `f(s, y(s))`, and one Gauss rule
/// with enough nodes gives its integral over the whole step exactly: no
/// feature, however narrow, can hide between them.
fn stepped_over(f: &dyn Rhs, fine: &Pass, cell: f64, estimate: &[f64]) -> Option<Vec<f64>> {
    /// A missed change this fraction of the estimate is already suspicious.
    const SHARE: f64 = 0.1;
    // `N` nodes are exact up to degree `2 N - 1`.
    let (rule, exact): (&[(f64, f64)], bool) = match f.degree() {
        Some(0 | 1) => (&GAUSS_3, true),
        Some(2) => (&GAUSS_5, true),
        Some(3) => (&GAUSS_7, true),
        _ => (&GAUSS_3, false),
    };
    /// Samples evaluated together.
    const BATCH: usize = 256;
    /// Places returned: each costs the passes that follow some fifty steps.
    const PLACES: usize = 32;
    let n = f.dim();
    let pieces = |seg: &Segment| {
        if exact {
            1
        } else {
            (seg.h / cell).ceil() as usize
        }
    };
    let long: Vec<&Segment> = fine.segments.iter().filter(|seg| seg.h > cell).collect();
    let mut rest = &long[..];
    let mut foci = Vec::new();
    // Samples: fractions of their step, positions, and a column per component.
    let (mut theta, mut s) = (Vec::new(), Vec::new());
    let (mut y, mut dy) = (Vec::new(), Vec::new());
    while !rest.is_empty() {
        theta.clear();
        s.clear();
        let mut steps = 0;
        // Step `k` of this batch has the samples `ends[k]..ends[k + 1]`.
        let mut ends = vec![0];
        while steps < rest.len() && theta.len() < BATCH {
            let seg = rest[steps];
            let count = pieces(seg);
            for &(at, _) in rule {
                theta.extend((0..count).map(|k| (k as f64 + at) / count as f64));
            }
            let step = &theta[ends[steps]..];
            s.extend(step.iter().map(|theta| seg.t + theta * seg.h));
            steps += 1;
            ends.push(theta.len());
        }
        let (batch, later) = rest.split_at(steps);
        rest = later;
        let points = theta.len();
        y.resize(n * points, 0.0);
        dy.resize(n * points, 0.0);
        for (i, column) in y.chunks_exact_mut(points).enumerate() {
            for (seg, at) in batch.iter().zip(ends.windows(2)) {
                seg.sample(i, &theta[at[0]..at[1]], &mut column[at[0]..at[1]]);
            }
        }
        if f.eval_many(&s, &y, &mut dy).is_err() {
            return Some(Vec::new());
        }
        for ((i, column), estimate) in dy.chunks_exact(points).enumerate().zip(estimate) {
            for (seg, at) in batch.iter().zip(ends.windows(2)) {
                let count = pieces(seg);
                let mean: f64 = column[at[0]..at[1]]
                    .chunks_exact(count)
                    .zip(rule)
                    .map(|(part, (_, weight))| weight * part.iter().sum::<f64>())
                    .sum::<f64>()
                    / count as f64;
                let excess = (mean * seg.h - seg.change(i)).abs() / estimate;
                // A NaN difference is suspicious as well.
                if excess.is_nan() || excess > SHARE {
                    let slope = seg.change(i) / seg.h;
                    let deviation = |p: &usize| (column[*p] - slope).abs();
                    // `total_cmp` puts a NaN above every number.
                    foci.extend(
                        (at[0]..at[1])
                            .max_by(|p, q| deviation(p).total_cmp(&deviation(q)))
                            .map(|p| (excess, s[p])),
                    );
                }
            }
        }
    }
    if foci.is_empty() {
        return None;
    }
    foci.sort_by(|(p, _), (q, _)| q.total_cmp(p));
    foci.truncate(PLACES);
    let mut foci: Vec<f64> = foci.into_iter().map(|(_, s)| s).collect();
    foci.sort_by(f64::total_cmp);
    Some(foci)
}

/// Integrate `y' = f(t, y)`, `y(start) = y0`, over the interval between
/// `start` and `end` (in either direction).
pub fn solve(f: &dyn Rhs, start: f64, end: f64, y0: &[f64], options: Options) -> Result<Solution> {
    let n = f.dim();
    if y0.len() != n {
        return Err(Error::InvalidArgument(
            "initial state has the wrong length".into(),
        ));
    }
    if !(start.is_finite() && end.is_finite() && start != end) {
        return Err(Error::InvalidArgument(
            "numeric_solution needs a finite interval of positive length".into(),
        ));
    }
    if !(options.tolerance.is_finite() && options.tolerance > 0.0) {
        return Err(Error::InvalidArgument(
            "tolerance must be finite and positive".into(),
        ));
    }
    let tolerance = options.tolerance.max(1e3 * f64::EPSILON);
    let options = Options {
        tolerance,
        ..options
    };
    let span = (end - start).abs();
    let peaks = f.quadratic_peaks();
    for &(center, width) in peaks {
        if center.is_nan()
            || ((start.min(end)..=start.max(end)).contains(&center)
                && width / 16.0 <= 16.0 * f64::EPSILON * center.abs().max(f64::MIN_POSITIVE))
        {
            return Err(Error::InvalidArgument(
                "numeric_solution could not check a visible forcing peak at the available time precision".into(),
            ));
        }
    }
    let direction = if start <= end { 1.0 } else { -1.0 };
    let whole = Cap {
        step: span,
        foci: Vec::new(),
        peaks,
        direction,
        peak_step: 1.0 / 8.0,
    };
    let coarse = pass(f, start, end, y0, tolerance, &whole, &options)?;
    let (mut fine, mut error_estimate) = refine(f, start, end, y0, &coarse, Vec::new(), &options)?;
    // Two adaptive passes that both step over a narrow feature (a forcing
    // peak between the stages of one long step) agree on the same wrong
    // answer, so their gap alone is no evidence. When the returned pass took
    // a step longer than `span / PROBE_STEPS`, check it against a pass whose
    // steps are capped there; if the two disagree by more than the estimate,
    // the estimate was wrong: redo the pair from the capped pass. The check
    // costs a thousand steps, so first look at the right-hand side along the
    // returned solution, which is far cheaper and shows such a feature. One
    // narrower than the capped steps could hide from them again, so they get
    // shorter towards the places where it showed.
    let probe_step = span / PROBE_STEPS;
    // Stiffness the checking pass met (a switch in auto mode).
    let mut stiffness = coarse.switched_at.or(coarse.detected_at);
    let suspicious = if start <= end {
        stepped_over(f, &fine, probe_step, &error_estimate)
    } else {
        stepped_over(&Reversed(f), &fine, probe_step, &error_estimate)
    };
    if let Some(foci) = suspicious {
        let cap = Cap {
            step: probe_step,
            foci,
            peaks,
            direction,
            peak_step: 1.0 / 8.0,
        };
        let probe = pass(f, start, end, y0, tolerance, &cap, &options)?;
        let (gap, _) = gaps(&fine, &probe, n);
        if gap.iter().zip(&error_estimate).any(|(g, e)| g > e) {
            stiffness = probe.switched_at.or(probe.detected_at);
            (fine, error_estimate) = refine(f, start, end, y0, &probe, cap.foci, &options)?;
        }
    }
    let reversed = start > end;
    Ok(Solution {
        domain: (start.min(end), start.max(end)),
        start,
        n,
        reversed,
        switched_at: fine.switched_at.map(|s| if reversed { -s } else { s }),
        // The fine pass's steps are capped by the coarse pass's count, which
        // for an explicit pass on a stiff problem keeps them inside the
        // stability region: the coarse pass is where stiffness shows. In
        // auto mode the coarse pass may switch while the returned one never
        // needs to; the switch is then recorded as a detection.
        detected_at: fine
            .detected_at
            .or(stiffness.filter(|_| fine.switched_at.is_none()))
            .map(|s| if reversed { -s } else { s }),
        implicit: options.method == crate::Method::Implicit,
        steps: fine.accepted,
        segments: fine.segments,
        error_estimate,
    })
}
