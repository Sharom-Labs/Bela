//! Width hints for forcing profiles visible before compilation.
use bela_core::build::evalf::{EvalfOptions, quadratic_peak::QuadraticPeak};
use bela_core::hash::ExprSet;
use bela_core::{Expr, Result};

pub(crate) fn visible(outputs: &[Expr], time: &Expr) -> Result<Vec<(f64, f64)>> {
    let c = time.context();
    let mut seen = ExprSet::default();
    let mut pending: Vec<_> = outputs.iter().collect();
    let mut peaks = Vec::new();
    while let Some(e) = pending.pop() {
        if !seen.insert(e.clone()) {
            continue;
        }
        if let Some(p) = QuadraticPeak::recognize_for_sampling(&c, e, time) {
            let center = p.center.as_number().map_or(f64::NAN, |n| n.to_f64());
            let scale = p.scale.as_number().map_or(f64::NAN, |n| n.to_f64());
            let width = if scale.is_finite() && scale > 0.0 {
                1.0 / scale.sqrt()
            } else {
                // The scale can overflow even though the width is a
                // representable binary64 number.
                let exponent = c.neg(&c.half())?;
                c.evalf(&c.pow(&p.scale, &exponent)?, 17, &EvalfOptions::default())
                    .ok()
                    .and_then(|e| e.as_number().map(|n| n.to_f64()))
                    .unwrap_or(0.0)
            };
            peaks.push((center, width));
        } else {
            pending.extend(e.args());
        }
    }
    Ok(peaks)
}
