//! Scaled least squares and the bounded profiled frequency search.
use super::NumericHost;

pub(super) struct Fit {
    pub loss: f64,
    pub coefficients: Vec<f64>,
    pub frequency: Option<f64>,
}

fn prefer(best: &mut Option<Fit>, fit: Option<Fit>) {
    if let Some(fit) = fit
        && best.as_ref().is_none_or(|b| fit.loss < b.loss)
    {
        *best = Some(fit);
    }
}

pub(super) fn profile<H: NumericHost>(
    host: &mut H,
    y: &[f64],
    linear: &[&[f64]],
    bounds: (f64, f64),
    mut nonlinear: Option<impl FnMut(f64) -> Result<Vec<f64>, H::Error>>,
    deadline: Option<f64>,
) -> Result<(Option<Fit>, bool), H::Error> {
    let has_frequency = nonlinear.is_some();
    let mut evaluate = |frequency: Option<f64>| -> Result<(Option<Fit>, bool), H::Error> {
        if host.clock()? >= deadline.unwrap_or(f64::INFINITY) {
            return Ok((None, true));
        }
        let extra = match (frequency, nonlinear.as_mut()) {
            (Some(w), Some(column)) => Some(column(w)?),
            _ => None,
        };
        let columns = linear
            .iter()
            .copied()
            .chain(extra.as_deref())
            .collect::<Vec<_>>();
        Ok((scaled_fit(host, y, &columns, frequency)?, false))
    };
    // Return at once on a deadline, even if an earlier probe fit this model.
    macro_rules! probe {
        ($best:expr, $w:expr) => {{
            let (fit, timed_out) = evaluate($w)?;
            if timed_out {
                return Ok((None, true));
            }
            prefer($best, fit);
        }};
    }
    let mut best = None;
    if !has_frequency {
        probe!(&mut best, None);
        return Ok((best, false));
    }
    let (lo, hi) = bounds;
    let mut step = (hi - lo) / 16.0;
    let mut center = lo;
    for i in 0..=16 {
        let w = if i == 16 {
            hi
        } else {
            lo + f64::from(i) * step
        };
        probe!(&mut best, Some(w));
    }
    for _ in 0..27 {
        if let Some(fit) = &best {
            center = fit.frequency.expect("frequency probe");
        }
        probe!(&mut best, Some(lo.max(center - step / 2.0)));
        probe!(&mut best, Some(hi.min(center + step / 2.0)));
        step /= 2.0;
    }
    Ok((best, false))
}

fn scaled_fit<H: NumericHost>(
    host: &mut H,
    y: &[f64],
    columns: &[&[f64]],
    frequency: Option<f64>,
) -> Result<Option<Fit>, H::Error> {
    let mut a = Vec::with_capacity(y.len() * columns.len());
    let mut scales = Vec::with_capacity(columns.len());
    if columns.iter().any(|col| col.iter().any(|x| !x.is_finite())) {
        return Ok(None);
    }
    for col in columns {
        let scale = col.iter().map(|x| x.abs()).fold(0.0, f64::max);
        scales.push(if scale == 0.0 { 1.0 } else { scale });
    }
    for i in 0..y.len() {
        a.extend(
            columns
                .iter()
                .zip(&scales)
                .map(|(col, scale)| col[i] / scale),
        );
    }
    let Some((coefficients, loss)) = host.least_squares(&a, y, columns.len())? else {
        return Ok(None);
    };
    if coefficients.len() != scales.len() {
        return Err(bela_core::Error::InvalidArgument(
            "least-squares result length does not match the design matrix".into(),
        )
        .into());
    }
    Ok(Some(Fit {
        loss,
        coefficients: coefficients
            .into_iter()
            .zip(scales)
            .map(|(x, scale)| x / scale)
            .collect(),
        frequency,
    }))
}
