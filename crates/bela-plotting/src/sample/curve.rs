//! Adaptive sampling of curves of one parameter, split into segments that
//! never join across a pole, a jump or an undefined stretch.

use super::{Break, BreakKind, Curve, Segment};

/// A vector-valued function of the parameter, writing its outputs.
pub(crate) type Eval<'a> = dyn FnMut(f64, &mut [f64]) + 'a;

/// Whether the function is proved continuous (finite and defined) on the
/// parameter interval `[lo, hi]`; `false` when that is not proved.
pub(crate) type Continuity<'a> = dyn FnMut(f64, f64) -> bool + 'a;

/// A relative step at or below which two values are equal up to rounding.
const NOISE: f64 = 1e-10;

struct Sampler<'a, 'b> {
    f: &'a mut Eval<'b>,
    continuous: &'a mut Continuity<'b>,
    /// Whether `continuous` can prove every operation of the function
    /// continuous, so that searching every unproved part terminates at
    /// the breaks; otherwise one path per neighbour pair is followed.
    exhaustive: bool,
    dim: usize,
    /// Robust spread of each output over the initial grid.
    scale: Vec<f64>,
    budget: usize,
    min_dx: f64,
    tolerance: f64,
    flagged: Vec<[f64; 2]>,
}

#[derive(Clone)]
struct Point {
    t: f64,
    v: Vec<f64>,
}

impl Point {
    fn finite(&self) -> bool {
        self.v.iter().all(|v| v.is_finite())
    }
    fn defined(&self) -> bool {
        self.v.iter().all(|v| !v.is_nan())
    }
}

impl Sampler<'_, '_> {
    fn at(&mut self, t: f64) -> Point {
        let mut v = vec![0.0; self.dim];
        (self.f)(t, &mut v);
        Point { t, v }
    }

    /// Points strictly between `p` and `q`, in order. An interval that
    /// still bends at the finest spacing holds a pole or a jump: it is
    /// recorded in `flagged`.
    fn refine(&mut self, p: &Point, q: &Point, depth: u32, out: &mut Vec<Point>) {
        if self.budget == 0 || depth == 0 {
            return;
        }
        let m = self.at(0.5 * (p.t + q.t));
        self.budget -= 1;
        let finite = p.finite() && q.finite() && m.finite();
        let split = if finite {
            (0..self.dim).any(|k| {
                let chord = 0.5 * (p.v[k] + q.v[k]);
                (m.v[k] - chord).abs() > self.tolerance * self.scale[k]
            })
        } else {
            // Locate where the curve leaves its domain or blows up.
            !(p.v.iter().all(|v| v.is_nan())
                && q.v.iter().all(|v| v.is_nan())
                && m.v.iter().all(|v| v.is_nan()))
        };
        if split && q.t - p.t <= 2.0 * self.min_dx {
            if finite
                && self.big(p, q).max(self.bulge(p, &m, q)) > 0.05
                && !(self.continuous)(p.t, q.t)
            {
                self.flagged.push([p.t, q.t]);
            }
            out.push(m);
        } else if split {
            self.refine(p, &m, depth - 1, out);
            out.push(m.clone());
            self.refine(&m, q, depth - 1, out);
        } else {
            out.push(m);
        }
    }
}

impl Sampler<'_, '_> {
    /// The step from `p` to `q`, relative to the curve's scale or to the
    /// values themselves where they are larger (steep but continuous
    /// stretches next to a pole are not breaks).
    fn big(&self, p: &Point, q: &Point) -> f64 {
        (0..self.dim)
            .map(|k| {
                let size = self.scale[k].max(p.v[k].abs()).max(q.v[k].abs());
                (q.v[k] - p.v[k]).abs() / size
            })
            .fold(0.0, f64::max)
    }

    /// How far `m` sticks out from the chord of `p` and `q`, relative as in
    /// [`Self::big`]: an even pole shows as a midpoint far above both ends.
    fn bulge(&self, p: &Point, m: &Point, q: &Point) -> f64 {
        (0..self.dim)
            .map(|k| {
                let size = self.scale[k].max(p.v[k].abs()).max(q.v[k].abs());
                (m.v[k] - 0.5 * (p.v[k] + q.v[k])).abs() / size
            })
            .fold(0.0, f64::max)
    }

    fn size(&self, p: &Point) -> f64 {
        (0..self.dim)
            .map(|k| p.v[k].abs() / self.scale[k])
            .fold(0.0, f64::max)
    }

    /// Whether the step from `a` to `b` (at the finest spacing) is a jump:
    /// it does not shrink with the spacing. A continuous function changes
    /// over the neighbouring stretches 1024 times as wide by far more than
    /// over `[a, b]`; across a jump the step stays as large as the change
    /// beside it, however fine the spacing. `[lo, hi]` is the piece.
    fn persists(&mut self, a: &Point, b: &Point, lo: f64, hi: f64) -> bool {
        let wide = 1024.0 * (b.t - a.t);
        let left = (a.t > lo).then(|| self.at((a.t - wide).max(lo)));
        let right = (b.t < hi).then(|| self.at((b.t + wide).min(hi)));
        if left.iter().chain(&right).any(|p| !p.finite()) {
            return true;
        }
        (0..self.dim).any(|k| {
            let step = (b.v[k] - a.v[k]).abs();
            let size = self.scale[k].max(a.v[k].abs()).max(b.v[k].abs());
            let beside = left
                .iter()
                .map(|l| (a.v[k] - l.v[k]).abs())
                .chain(right.iter().map(|r| (r.v[k] - b.v[k]).abs()))
                .fold(0.0, f64::max);
            step > NOISE * size && step > beside / 16.0
        })
    }

    /// Whether the curve grows without bound towards the break bracketed
    /// by `[lo, hi]` (inside the piece `[start, end]`): beside the bracket
    /// it is far larger than 1024 times as far away, on some side. Across a
    /// jump both one-sided values settle instead.
    fn grows(&mut self, lo: f64, hi: f64, start: f64, end: f64) -> bool {
        let w = (hi - lo).max(self.min_dx);
        let sides = [
            (lo - w, lo - 1024.0 * w, lo - w >= start),
            (hi + w, hi + 1024.0 * w, hi + w <= end),
        ];
        sides.into_iter().any(|(near, far, inside)| {
            if !inside {
                return false;
            }
            let (n, f) = (self.at(near), self.at(far.clamp(start, end)));
            (0..self.dim).any(|k| {
                let (n, f) = (n.v[k].abs(), f.v[k].abs());
                n.is_infinite() || (n.is_finite() && f > 0.0 && n > 100.0 * f)
            })
        })
    }

    /// Bisect every neighbour pair not proved continuous that has a step
    /// (or large values rising towards it from both sides) down to the
    /// finest spacing, keeping a half not proved continuous: a step that
    /// persists there is a jump, and values that keep growing a pole,
    /// flagged even where the refinement budget ran out first. Jumps of
    /// any size are found; no relative threshold joins them.
    fn verify(&mut self, points: &[Point]) {
        let sizes: Vec<f64> = points.iter().map(|p| self.size(p)).collect();
        let (lo, hi) = match (points.first(), points.last()) {
            (Some(first), Some(last)) => (first.t, last.t),
            _ => return,
        };
        for i in 0..points.len().saturating_sub(1) {
            let (a, b) = (points[i].clone(), points[i + 1].clone());
            if !(a.finite() && b.finite()) {
                continue;
            }
            let peak = (i == 0 || sizes[i] >= sizes[i - 1])
                && (i + 2 >= points.len() || sizes[i + 1] >= sizes[i + 2])
                && sizes[i].max(sizes[i + 1]) > 10.0;
            if self.flagged.iter().any(|f| f[0] >= a.t && f[1] <= b.t) {
                continue;
            }
            if (self.continuous)(a.t, b.t) {
                continue;
            }
            if self.exhaustive {
                // Every part not proved continuous is searched, so several
                // breaks between two samples (tan(x) sampled coarsely over
                // a long range) are all found.
                let mut budget = 512;
                self.explore(a, b, lo, hi, &mut budget);
            } else if peak || self.big(&a, &b) > NOISE {
                self.bisect(a, b, lo, hi);
            }
        }
    }

    /// Split `[a, b]` until each part is proved continuous or narrow, and
    /// bisect the narrow parts not proved continuous.
    fn explore(&mut self, a: Point, b: Point, lo: f64, hi: f64, budget: &mut usize) {
        if *budget == 0 || b.t - a.t <= 64.0 * self.min_dx {
            self.bisect(a, b, lo, hi);
            return;
        }
        *budget -= 1;
        let m = self.at(0.5 * (a.t + b.t));
        if !m.finite() {
            self.flagged.push([a.t, b.t]);
            return;
        }
        for (p, q) in [(a, m.clone()), (m, b)] {
            if !(self.continuous)(p.t, q.t) {
                self.explore(p, q, lo, hi, budget);
            }
        }
    }

    /// Bisect `[a, b]` down to the finest spacing, keeping a half not
    /// proved continuous, and flag what persists there.
    fn bisect(&mut self, mut a: Point, mut b: Point, lo: f64, hi: f64) {
        let mut broken = false;
        for _ in 0..64 {
            let m = self.at(0.5 * (a.t + b.t));
            if !m.finite() {
                broken = true;
                break;
            }
            let near_pole = self.size(&m).max(self.size(&a)).max(self.size(&b)) > 10.0;
            let step = self.big(&a, &b).max(self.bulge(&a, &m, &b));
            if step <= NOISE {
                break;
            }
            if b.t - a.t <= 2.0 * self.min_dx {
                // Next to a pole the values still change by a good part
                // of themselves at the finest spacing (an even pole only
                // shows as a bulge); a jump persists.
                broken = (near_pole && step > 0.05) || self.persists(&a, &b, lo, hi);
                break;
            }
            let (left_proved, right_proved) =
                ((self.continuous)(a.t, m.t), (self.continuous)(m.t, b.t));
            if left_proved && right_proved {
                break;
            }
            let left = if left_proved != right_proved {
                right_proved
            } else if near_pole {
                // Near a pole the values grow towards it: keep the
                // half whose far end is larger.
                self.size(&a) >= self.size(&b)
            } else {
                self.big(&a, &m) >= self.big(&m, &b)
            };
            if left {
                b = m;
            } else {
                a = m;
            }
        }
        if broken {
            self.flagged.push([a.t, b.t]);
        }
    }
}

/// Quantile `q` of the sorted finite values (linear interpolation).
fn quantile(sorted: &[f64], q: f64) -> f64 {
    if sorted.is_empty() {
        return 0.0;
    }
    let at = q * (sorted.len() - 1) as f64;
    let (i, frac) = (at.floor() as usize, at.fract());
    let next = sorted[(i + 1).min(sorted.len() - 1)];
    sorted[i] + frac * (next - sorted[i])
}

fn sorted_finite(values: impl Iterator<Item = f64>) -> Vec<f64> {
    let mut v: Vec<f64> = values.filter(|v| v.is_finite()).collect();
    v.sort_by(f64::total_cmp);
    v
}

/// The spread used to judge flatness and jumps: the central 90% of the
/// values, or their full range when that is zero.
fn spread(sorted: &[f64]) -> f64 {
    let full = sorted.last().copied().unwrap_or(0.0) - sorted.first().copied().unwrap_or(0.0);
    // A curve that is flat almost everywhere (a narrow peak) still has the
    // scale of its peak, not of the noise around zero.
    let s = (quantile(sorted, 0.95) - quantile(sorted, 0.05)).max(1e-3 * full);
    if s > 0.0 {
        s
    } else {
        sorted.first().map_or(1.0, |v| v.abs().max(1.0))
    }
}

/// Sample `f` (with `dim` outputs) for parameters in `[a, b]`, splitting at
/// the engine's break points. `curve_of` maps a point to its plotted
/// coordinates (the parameter and value for a graph; the outputs for a
/// parametric curve).
#[allow(clippy::too_many_arguments)]
pub(crate) fn sample(
    f: &mut Eval<'_>,
    continuous: &mut Continuity<'_>,
    exhaustive: bool,
    dim: usize,
    a: f64,
    b: f64,
    breaks: &[Break],
    samples: usize,
    graph: bool,
) -> Curve {
    let width = b - a;
    let eps = width * 1e-9;
    let mut cuts: Vec<f64> = breaks
        .iter()
        .map(|br| br.at)
        .filter(|&t| t > a + eps && t < b - eps)
        .collect();
    cuts.sort_by(f64::total_cmp);
    cuts.dedup_by(|p, q| (*p - *q).abs() <= eps);
    let mut ends = vec![a];
    ends.extend(&cuts);
    ends.push(b);

    let mut s = Sampler {
        f,
        continuous,
        exhaustive,
        dim,
        scale: vec![1.0; dim],
        budget: 0,
        min_dx: width * 2f64.powi(-24),
        tolerance: 0.002,
        flagged: Vec::new(),
    };
    // The initial grid of each piece, its ends nudged inside at a break so
    // each side shows its own one-sided limit.
    let mut grids: Vec<Vec<Point>> = Vec::new();
    for w in ends.windows(2) {
        let lo = if w[0] == a { a } else { w[0] + eps };
        let hi = if w[1] == b { b } else { w[1] - eps };
        let n = ((samples as f64 * (w[1] - w[0]) / width).round() as usize).max(8);
        let grid = (0..=n)
            .map(|i| s.at(lo + (hi - lo) * i as f64 / n as f64))
            .collect();
        grids.push(grid);
    }
    let initial: Vec<Vec<f64>> = (0..dim)
        .map(|k| sorted_finite(grids.iter().flatten().map(|p| p.v[k])))
        .collect();
    s.scale = initial.iter().map(Vec::as_slice).map(spread).collect();

    let mut curve = Curve::default();
    for (piece, grid) in grids.into_iter().enumerate() {
        let mut points = Vec::with_capacity(grid.len() * 2);
        s.flagged.clear();
        for w in grid.windows(2) {
            points.push(w[0].clone());
            // Each starting interval has its own budget, so a busy stretch
            // cannot starve the rest of the curve.
            s.budget = 256;
            s.refine(&w[0], &w[1], 40, &mut points);
        }
        points.extend(grid.last().cloned());
        s.verify(&points);
        let found = clusters(&mut s.flagged);
        // Split into segments at undefined points and at flagged clusters
        // (a cluster's own points are left out: they straddle the break).
        let mut current: Vec<&Point> = Vec::new();
        let mut gap_start: Option<f64> = None;
        let mut last_defined: Option<f64> = (piece > 0).then(|| ends[piece]);
        let mut next_cluster = 0;
        let mut before: Option<&Point> = None;
        let first = points.first().map_or(f64::NAN, |p| p.t);
        for p in &points {
            while next_cluster < found.len() && found[next_cluster][1] < p.t {
                // The cluster lies between the previous point and this one.
                let [lo, hi] = found[next_cluster];
                let outside = |q: Option<&Point>| {
                    q.is_some_and(|q| (0..dim).any(|k| q.v[k].abs() > 10.0 * s.scale[k]))
                };
                let pole = outside(before) || outside(Some(p));
                let last = points.last().map_or(lo, |q| q.t);
                let kind = if pole || s.grows(lo, hi, first, last) {
                    BreakKind::Pole
                } else {
                    BreakKind::Jump
                };
                // A cluster against an engine break is that break's own.
                if !(piece > 0 && lo <= first + 4.0 * s.min_dx) {
                    curve.breaks.push(Break {
                        at: 0.5 * (lo + hi),
                        kind,
                        value: f64::NAN,
                    });
                }
                flush(&mut curve, &mut current, graph);
                next_cluster += 1;
            }
            if next_cluster < found.len() && found[next_cluster][0] <= p.t {
                flush(&mut curve, &mut current, graph);
                continue;
            }
            if !p.finite() {
                if p.defined() {
                    // Infinite at a sample point: a pole hit exactly.
                    curve.breaks.push(Break {
                        at: p.t,
                        kind: BreakKind::Pole,
                        value: f64::NAN,
                    });
                }
                if !p.defined() && gap_start.is_none() {
                    gap_start = Some(last_defined.unwrap_or(p.t));
                }
                flush(&mut curve, &mut current, graph);
                continue;
            }
            if let Some(start) = gap_start.take() {
                curve.gaps.push([start, p.t]);
            }
            last_defined = Some(p.t);
            before = Some(p);
            current.push(p);
        }
        if let Some(start) = gap_start {
            curve.gaps.push([start, ends[piece + 1]]);
        }
        flush(&mut curve, &mut current, graph);
        curve.piece_ends.push(curve.segments.len());
    }
    if graph {
        let values = &initial[0];
        curve.view = Some([quantile(values, 0.05), quantile(values, 0.95)]);
        curve.full = values
            .first()
            .zip(values.last())
            .map(|(lo, hi)| [*lo, *hi]);
    }
    merge_gaps(&mut curve.gaps);
    curve.breaks = merge_breaks(std::mem::take(&mut curve.breaks), width * 1e-4);
    curve
}

/// One break per group of nearby breaks of a kind (the middle one): a pole
/// is seen both as an infinite sample and as clusters on either side.
fn merge_breaks(mut breaks: Vec<Break>, within: f64) -> Vec<Break> {
    breaks.sort_by(|p, q| p.at.total_cmp(&q.at));
    let mut out = Vec::new();
    let mut i = 0;
    while i < breaks.len() {
        let mut j = i + 1;
        while j < breaks.len()
            && breaks[j].kind == breaks[i].kind
            && breaks[j].at - breaks[j - 1].at <= within
        {
            j += 1;
        }
        out.push(breaks[(i + j - 1) / 2]);
        i = j;
    }
    out
}

fn flush(curve: &mut Curve, current: &mut Vec<&Point>, graph: bool) {
    if !current.is_empty() {
        let dim = current[0].v.len();
        let mut coords = Vec::new();
        if graph {
            coords.push(current.iter().map(|p| p.t).collect());
        }
        for k in 0..dim {
            coords.push(current.iter().map(|p| p.v[k]).collect());
        }
        curve.segments.push(Segment {
            parameter: current.iter().map(|p| p.t).collect(),
            coords,
        });
    }
    current.clear();
}

fn merge_gaps(gaps: &mut Vec<[f64; 2]>) {
    gaps.sort_by(|p, q| p[0].total_cmp(&q[0]));
    let mut out: Vec<[f64; 2]> = Vec::new();
    for g in gaps.drain(..) {
        match out.last_mut() {
            Some(last) if g[0] <= last[1] => last[1] = last[1].max(g[1]),
            _ => out.push(g),
        }
    }
    *gaps = out;
}

/// Merge flagged intervals that touch into clusters, in order.
fn clusters(flagged: &mut [[f64; 2]]) -> Vec<[f64; 2]> {
    flagged.sort_by(|p, q| p[0].total_cmp(&q[0]));
    let mut out: Vec<[f64; 2]> = Vec::new();
    for f in flagged.iter() {
        match out.last_mut() {
            Some(last) if f[0] <= last[1] => last[1] = last[1].max(f[1]),
            _ => out.push(*f),
        }
    }
    out
}
