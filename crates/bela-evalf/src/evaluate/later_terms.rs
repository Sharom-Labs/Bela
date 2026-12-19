//! What the terms of a sum do after the ones added directly, told from a few
//! of them: whether they vanish, or rise to a peak that has to be added term
//! by term.

use super::*;

/// The terms of a sum, by their distance from the first.
pub(super) struct LaterTerms<'a> {
    pub(super) context: &'a Context,
    pub(super) summand: &'a Expr,
    pub(super) index: &'a Expr,
    pub(super) start: &'a Expr,
    /// The number of terms of a finite sum.
    pub(super) end: Option<i64>,
}

/// The most terms added directly to reach past a peak.
const MOST_TERMS: i64 = 20_000;

impl LaterTerms<'_> {
    /// Log2 of the size of a term: minus infinity for zero, `None` when it
    /// can't be told.
    fn size(&self, k: i64) -> Option<f64> {
        let c = Evaluator(self.context);
        c.quietly(|| {
            // A power with a large integer for its exponent would be exact.
            let offset = if k <= 256 {
                c.int(k)
            } else {
                // Enough bits that terms which cancel, like those of
                // log(k + 1) - log(k) - 1/(k + 1), leave no noise.
                c.float_mpf(mp::from_int(Int::from(k), 256, RND), 256, true)
            };
            let at = c.add_(vec![self.start.clone(), offset]);
            let term = c.subs_(self.summand, self.index, &at).ok()?;
            let value = c.evalf(&term, 3, &EvalfOptions::default()).ok()?;
            let value = c.func_(Func::Abs, vec![value]);
            match value.as_number()? {
                n if n.is_zero() => Some(f64::NEG_INFINITY),
                n => {
                    let m = n.to_mpf(53);
                    let top = fastlog(Some(&m));
                    let unit = mp::mpf_shift(&m, -top.clone());
                    Some(top.to_f64() + mp::to_float(&unit, RND).log2())
                }
            }
        })
    }

    fn contains(&self, k: i64) -> bool {
        self.end.is_none_or(|end| k < end)
    }

    /// Whether the terms after `k`, itself below `2**eps`, are too, as far
    /// as a few of them tell: neither rising at `k`, nor larger further on.
    pub(super) fn vanish(&self, k: i64, eps: f64) -> bool {
        let size = |k: i64| {
            if self.contains(k) { self.size(k) } else { None }
        };
        let (Some(a), Some(b), Some(c)) = (size(k), size(k + 1), size(k + 2)) else {
            // At the end, or too small to tell.
            return true;
        };
        // Three neighbours, for terms that alternate with zero or with a
        // smaller one.
        if b.max(c) > a.max(b) && b.max(c) > eps - 64.0 || b.max(c) > eps {
            return false;
        }
        if b.max(c) > a.max(b) && self.rises_to(k, eps) {
            return false;
        }
        [8, 128, 1024]
            .into_iter()
            .map_while(|far| Some((far as f64, size(k + far)?)))
            .all(|(far, size)| size + far.log2() <= eps)
    }

    /// Whether terms that rise at `k` get past `2**eps` before they fall.
    fn rises_to(&self, k: i64, eps: f64) -> bool {
        let mut last = f64::NEG_INFINITY;
        for j in 0..40 {
            let far = k + (1 << j);
            let Some(size) = self.contains(far).then(|| self.size(far)).flatten() else {
                return false;
            };
            if size > eps {
                return true;
            }
            if size < last {
                let (_, height) = self.summit(k.max(k + (1 << j) / 4), far);
                return height > eps;
            }
            last = size;
        }
        false
    }

    /// The number of terms to add directly, at least `direct`, so that no
    /// sharp peak is left to the Euler-Maclaurin formula: it replaces the
    /// rest by its integral and corrections from the derivatives at the
    /// ends, which say nothing of a peak a few terms wide. One below
    /// `2**eps` doesn't count, nor does an oscillation, which comes back up
    /// to its height. An error when that takes too many terms.
    pub(super) fn past_sharp_peak(&self, direct: i64, bits: i64, eps: f64) -> Result<i64, Fail> {
        let mut direct = direct;
        'peaks: loop {
            let mut sizes = Vec::new();
            for j in 0..40 {
                let k = direct + (1 << j) - 1;
                if !self.contains(k) {
                    break;
                }
                let Some(size) = self.size(k) else { break };
                sizes.push((k, size));
            }
            for w in sizes.windows(3) {
                if w[1].1 > w[0].1 && w[1].1 > w[2].1 {
                    let (top, height) = self.summit(w[0].0, w[2].0);
                    // As wide as this, the integral is right to the digits
                    // asked for: exp(-2 pi w) for a pole w from the axis.
                    let wide = bits / 8 + 1;
                    if height + (wide as f64).log2() < eps {
                        continue;
                    }
                    let side = (0..4).filter_map(|j| self.size(top + wide + j));
                    let Some(side) = side.max_by(f64::total_cmp) else {
                        continue;
                    };
                    if height - side < 1.0 {
                        continue;
                    }
                    let past = top + bits.max(64);
                    if past > MOST_TERMS {
                        return Err(Fail::NotImpl);
                    }
                    direct = past.min(self.end.unwrap_or(past)).max(direct + 1);
                    if !self.contains(direct) {
                        return Ok(direct);
                    }
                    continue 'peaks;
                }
            }
            return Ok(direct);
        }
    }

    /// The largest term between two, and its size, by ternary search.
    fn summit(&self, low: i64, high: i64) -> (i64, f64) {
        let (mut low, mut high) = (low, high);
        let size = |k: i64| self.size(k).unwrap_or(f64::NEG_INFINITY);
        while high - low > 2 {
            let third = (high - low) / 3;
            let (a, b) = (low + third, high - third);
            if size(a) < size(b) {
                low = a;
            } else {
                high = b;
            }
        }
        (low..=high)
            .map(|k| (k, size(k)))
            .max_by(|a, b| a.1.total_cmp(&b.1))
            .expect("a term")
    }
}
