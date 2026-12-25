//! Honest plot data for the native `plot` operation: what to draw, not how.
//!
//! Every series is computed here, so the Python renderers and C callers get
//! the same data. Curves are sampled adaptively (denser where they bend,
//! oscillate or approach a singularity) and split into segments that never
//! join across a pole, a jump or an undefined stretch. Break points come
//! first from the engine (the boundary of the continuous domain), then from
//! jumps that persist under refinement. Implicit curves and regions are
//! decided by outward-rounded interval arithmetic, so a thin feature is
//! never missed.

mod curve;
mod interval;
mod region;
mod tape;

pub use interval::{Defined, Iv};
pub use region::{Cell, Region, Test, region};
pub use tape::{Tape, constant};

use bela_core::{Compound, Context, Expr, Node};

/// What happens to a curve at a break point.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BreakKind {
    /// The value grows without bound on at least one side.
    Pole,
    /// Both one-sided limits are finite and differ.
    Jump,
    /// Both one-sided limits agree, but the point itself is undefined.
    Hole,
}

impl BreakKind {
    pub fn name(self) -> &'static str {
        match self {
            BreakKind::Pole => "pole",
            BreakKind::Jump => "jump",
            BreakKind::Hole => "hole",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Break {
    /// The parameter value.
    pub at: f64,
    pub kind: BreakKind,
    /// For a hole, the value both sides approach (NaN otherwise).
    pub value: f64,
}

/// One connected piece of a curve. `coords[k][i]` is coordinate `k` of
/// point `i` (x and y for a graph; the components for a parametric curve).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Segment {
    pub parameter: Vec<f64>,
    pub coords: Vec<Vec<f64>>,
}

/// A sampled curve.
#[derive(Clone, Debug, Default)]
pub struct Curve {
    pub segments: Vec<Segment>,
    /// Breaks in parameter order, from the engine and from sampling.
    pub breaks: Vec<Break>,
    /// Parameter intervals where the curve is undefined or not real.
    pub gaps: Vec<[f64; 2]>,
    /// For a graph with poles or extreme values, a vertical range that
    /// shows its shape (the full range would flatten it).
    pub view: Option<[f64; 2]>,
    full: Option<[f64; 2]>,
    piece_ends: Vec<usize>,
}

/// The most periods of a periodic part over the plot range for which the
/// engine computes the continuous domain: its work grows with the number of
/// components, so `tan(x)` over (0, 1000) would take minutes. Beyond it the
/// sampler finds the breaks itself, with interval checks.
const MAX_ENGINE_PERIODS: f64 = 64.0;

/// An upper bound on how many periods any periodic part of `e` (a
/// trigonometric function, or the fractional part with period 1) runs
/// through for `x` in `[lo, hi]`, from an interval enclosure of its
/// argument; `None` when an argument cannot be enclosed.
fn periods_within(e: &Expr, x: &Expr, lo: f64, hi: f64) -> Option<f64> {
    use bela_core::Func::*;
    let mut most: f64 = 0.0;
    for node in bela_core::traverse::post_order(std::slice::from_ref(e)) {
        let period = match node.node() {
            Node::Func(Sin | Cos | Tan | Cot | Sec | Csc, _) => std::f64::consts::PI,
            Node::Func(Frac, _) => 1.0,
            _ => continue,
        };
        let argument = &node.args()[0];
        if !bela_core::traverse::has(argument, x) {
            continue;
        }
        let tape = Tape::compile(argument, std::slice::from_ref(x)).ok()?;
        let range = tape.eval_box(&[Iv::new(lo, hi)], &mut Vec::new());
        let width = range.hi - range.lo;
        if !width.is_finite() {
            return None;
        }
        most = most.max(width / period);
    }
    Some(most)
}

/// Break points of `e` in `x` strictly inside `(a, b)` that the engine
/// knows: the ends of the components of its continuous domain. An engine
/// that cannot decide gives none; sampling still splits at jumps it sees.
pub fn engine_breaks(ctx: &Context, e: &Expr, x: &Expr, a: &Expr, b: &Expr) -> Vec<f64> {
    let (Some(lo), Some(hi)) = (constant(a), constant(b)) else {
        return vec![];
    };
    if periods_within(e, x, lo, hi).is_none_or(|n| n > MAX_ENGINE_PERIODS) {
        return vec![];
    }
    let Ok(domain) = ctx
        .interval(a, b, false, false)
        .and_then(|interval| ctx.continuous_domain(e, x, &interval))
    else {
        return vec![];
    };
    let mut out = vec![];
    for node in bela_core::traverse::post_order(std::slice::from_ref(&domain)) {
        let candidates: &[Expr] = match node.node() {
            Node::Compound(Compound::Interval, args) => &args[..2],
            Node::Compound(Compound::FiniteSet, args) => args,
            _ => continue,
        };
        out.extend(
            candidates
                .iter()
                .filter_map(constant)
                .filter(|&t| t > lo && t < hi),
        );
    }
    out.sort_by(f64::total_cmp);
    out.dedup();
    out
}

fn eval1(tape: &Tape, t: f64, regs: &mut Vec<f64>) -> f64 {
    tape.eval(&[t], regs)
}

/// The kind of an engine break of a graph, from one-sided values, and
/// the limit at a hole.
fn classify(tape: &Tape, at: f64, width: f64, scale: f64) -> Option<(BreakKind, f64)> {
    let regs = &mut Vec::new();
    let near = width * 1e-9;
    let far = width * 1e-4;
    let side = |s: f64, regs: &mut Vec<f64>| {
        let (n, f) = (
            eval1(tape, at + s * near, regs),
            eval1(tape, at + s * far, regs),
        );
        // A pole grows without bound towards `at`: much larger near than
        // far, by the curve's scale or (over a long range, where the scale
        // is large) by orders of magnitude.
        let grows = n.is_finite()
            && f.is_finite()
            && (n.abs() > 4.0 * f.abs() + 10.0 * scale || (f != 0.0 && n.abs() > 1e3 * f.abs()));
        (n, n.is_infinite() || grows)
    };
    let (l, lpole) = side(-1.0, regs);
    let (r, rpole) = side(1.0, regs);
    if lpole || rpole {
        return Some((BreakKind::Pole, f64::NAN));
    }
    if !(l.is_finite() && r.is_finite()) {
        return None;
    }
    if (l - r).abs() > 1e-6 * scale.max(l.abs()) {
        return Some((BreakKind::Jump, f64::NAN));
    }
    let at_point = eval1(tape, at, regs);
    (!at_point.is_finite()).then_some((BreakKind::Hole, 0.5 * (l + r)))
}

/// The graph of `tape` (one variable) over `[a, b]`.
pub fn graph(tape: &Tape, a: f64, b: f64, engine: &[f64], samples: usize) -> Curve {
    let width = b - a;
    let mut regs = Vec::new();
    let mut f = |t: f64, out: &mut [f64]| out[0] = tape.eval(&[t], &mut regs);
    let given: Vec<Break> = engine
        .iter()
        .map(|&at| Break {
            at,
            kind: BreakKind::Hole,
            value: f64::NAN,
        })
        .collect();
    let (mut boxes, mut flags) = (Vec::new(), Vec::new());
    let mut continuous =
        |lo: f64, hi: f64| tape.continuous_on(&[Iv::new(lo, hi)], &mut boxes, &mut flags);
    let exhaustive = tape.proves_continuity();
    let mut curve = curve::sample(
        &mut f,
        &mut continuous,
        exhaustive,
        1,
        a,
        b,
        &given,
        samples,
        true,
    );
    let scale = curve
        .view
        .map_or(1.0, |[lo, hi]| (hi - lo).max(f64::MIN_POSITIVE));
    // Engine breaks: classify, and rejoin the curve where the engine was
    // only cautious (a domain end, or a continuous point).
    let mut kept = vec![];
    let mut joins = vec![];
    for (i, &at) in engine.iter().enumerate() {
        match classify(tape, at, width, scale) {
            Some((kind, value)) => kept.push(Break { at, kind, value }),
            None => joins.push(i),
        }
    }
    let near_engine = |t: f64| engine.iter().any(|&e| (e - t).abs() <= width * 1e-6);
    let mut breaks: Vec<Break> = curve
        .breaks
        .iter()
        .copied()
        .filter(|b| !near_engine(b.at))
        .collect();
    breaks.extend(kept);
    breaks.sort_by(|p, q| p.at.total_cmp(&q.at));
    curve.breaks = breaks;
    rejoin(&mut curve, &joins, width);
    let [lo, hi] = curve.view.unwrap_or([0.0, 0.0]);
    let span = hi - lo;
    let extreme = curve
        .full
        .is_some_and(|[min, max]| span > 0.0 && max - min > 20.0 * span);
    let poles = curve.breaks.iter().any(|b| b.kind == BreakKind::Pole);
    curve.view = (poles || extreme).then(|| {
        let pad = if span > 0.0 { 0.25 * span } else { 1.0 };
        [lo - pad, hi + pad]
    });
    curve
}

/// Join the last segment of piece `i` to the first of piece `i + 1` for
/// each listed engine break whose two sides meet.
fn rejoin(curve: &mut Curve, joins: &[usize], width: f64) {
    let mut segments = std::mem::take(&mut curve.segments);
    let mut ends = curve.piece_ends.clone();
    for &i in joins.iter().rev() {
        let (Some(&end), Some(&next_end)) = (ends.get(i), ends.get(i + 1)) else {
            continue;
        };
        let start = if i == 0 { 0 } else { ends[i - 1] };
        if end == start || next_end == end {
            continue;
        }
        let (left, right) = (end - 1, end);
        let (lp, rp) = (&segments[left], &segments[right]);
        let close = match (lp.parameter.last(), rp.parameter.first()) {
            (Some(p), Some(q)) => q - p <= width * 1e-8,
            _ => false,
        };
        if !close {
            continue;
        }
        let right = segments.remove(right);
        let left = &mut segments[left];
        left.parameter.extend(right.parameter);
        for (k, c) in right.coords.into_iter().enumerate() {
            left.coords[k].extend(c);
        }
        for e in ends.iter_mut().skip(i) {
            *e -= 1;
        }
    }
    curve.segments = segments;
}

/// A parametric curve: `tapes` are the components, all in one parameter.
pub fn parametric(tapes: &[Tape], a: f64, b: f64, engine: &[f64], samples: usize) -> Curve {
    let mut regs = Vec::new();
    let mut f = |t: f64, out: &mut [f64]| {
        for (k, tape) in tapes.iter().enumerate() {
            out[k] = tape.eval(&[t], &mut regs);
        }
    };
    let given: Vec<Break> = engine
        .iter()
        .map(|&at| Break {
            at,
            kind: BreakKind::Hole,
            value: f64::NAN,
        })
        .collect();
    let (mut boxes, mut flags) = (Vec::new(), Vec::new());
    let mut continuous = |lo: f64, hi: f64| {
        tapes
            .iter()
            .all(|tape| tape.continuous_on(&[Iv::new(lo, hi)], &mut boxes, &mut flags))
    };
    let exhaustive = tapes.iter().all(Tape::proves_continuity);
    let mut curve = curve::sample(
        &mut f,
        &mut continuous,
        exhaustive,
        tapes.len(),
        a,
        b,
        &given,
        samples,
        false,
    );
    curve.breaks.sort_by(|p, q| p.at.total_cmp(&q.at));
    curve
}

/// A surface `z = f(x, y)` on an `n` by `n` grid; NaN where undefined,
/// not real or infinite. Returns the x and y grids and z by row (y).
pub fn surface(
    tape: &Tape,
    x: [f64; 2],
    y: [f64; 2],
    n: usize,
) -> (Vec<f64>, Vec<f64>, Vec<Vec<f64>>) {
    let n = n.max(2);
    let grid = |[lo, hi]: [f64; 2]| -> Vec<f64> {
        (0..n)
            .map(|i| lo + (hi - lo) * i as f64 / (n - 1) as f64)
            .collect()
    };
    let (xs, ys) = (grid(x), grid(y));
    let mut regs = Vec::new();
    let z = ys
        .iter()
        .map(|&yv| {
            xs.iter()
                .map(|&xv| {
                    let v = tape.eval(&[xv, yv], &mut regs);
                    if v.is_finite() { v } else { f64::NAN }
                })
                .collect()
        })
        .collect();
    (xs, ys, z)
}

#[cfg(test)]
mod tests;
