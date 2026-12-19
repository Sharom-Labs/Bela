//! A formula matrix retains a bound scalar kernel, not the host callback.
use super::*;

mod structure;
use structure::{Axis, Window};

pub fn tabulate(
    c: &Context,
    (m, n): (usize, usize),
    mut f: impl FnMut(usize, usize) -> Result<Expr>,
) -> Result<Expr> {
    let count = m
        .checked_mul(n)
        .filter(|n| *n <= MAX_ENTRIES)
        .ok_or_else(|| {
            Error::Unsupported("formula fallback needs a bounded concrete shape".into())
        })?;
    let mut entries = Vec::with_capacity(count);
    if count != 0 {
        for i in 0..m {
            for j in 0..n {
                entries.push(f(i, j)?);
            }
        }
    }
    from_entries(c, m, n, entries)
}

pub fn from_formula(c: &Context, shape: (&Expr, &Expr), lambda: &Expr) -> Result<Expr> {
    let concrete = validate_shape(c, shape)?;
    let variables = c.lambda_variables(lambda)?;
    if variables.len() != 2 || c.lambda_signature(lambda)?.args().len() != 2 {
        return Err(Error::Type(
            "matrix formula must take two scalar indices".into(),
        ));
    }
    let body = c.lambda_expr(lambda)?;
    scalar(c, &body)?;
    let free = c.free_symbols(&body);
    if variables.iter().all(|v| !free.contains(v)) {
        return filled_sized(c, shape, vec![vec![body]]);
    }
    let (window, diagonal_constants) = structure::support(c, &body, &variables);
    if window.low > window.high {
        return filled_sized(c, shape, vec![vec![c.zero()]]);
    }
    let axis = structure::axis_kernel(c, lambda, &variables, &body);
    if (diagonal_constants || matches!(axis, Some((Axis::Difference, _))))
        && let Some(bands) = constant_bands(c, shape, lambda, window)?
    {
        return banded_sized(c, shape, bands);
    }
    if let Some((m, n)) = concrete
        && m.checked_mul(n).is_some_and(|len| len <= MAX_ENTRIES)
    {
        // A one-axis proof lets equivalent entries share one substitution.
        let mut cache = BTreeMap::new();
        return tabulate(c, (m, n), |i, j| {
            if !window.contains(j as i64 - i as i64) {
                return Ok(c.zero());
            }
            if let Some((axis, kernel)) = &axis {
                let key = axis.key(c, &c.int(i as i64), &c.int(j as i64))?;
                if let Some(value) = cache.get(&key) {
                    return Ok(Expr::clone(value));
                }
                let value = c.lambda_call1(kernel, &key)?;
                scalar(c, &value)?;
                cache.insert(key, value.clone());
                return Ok(value);
            }
            apply(c, lambda, i, j)
        });
    }
    let (tag, kernel) = axis.map_or_else(|| (0, c.zero()), |(axis, kernel)| (axis.tag(), kernel));
    Ok(make(
        c,
        Head::NativeFormulaMatrix,
        vec![
            shape.0.clone(),
            shape.1.clone(),
            lambda.clone(),
            c.int(window.low),
            c.int(window.high),
            c.int(tag),
            kernel,
        ],
    ))
}

// A formula is zero for bands outside the shape, whereas the explicit band
// constructor rejects such offsets. Do not transfer unproved validity.
fn constant_bands(
    c: &Context,
    shape: (&Expr, &Expr),
    lambda: &Expr,
    window: Window,
) -> Result<Option<Vec<(i64, Band)>>> {
    if window.high.saturating_sub(window.low) >= 64 {
        return Ok(None);
    }
    let mut bands = Vec::new();
    for k in window.low..=window.high {
        let (i, j) = ((-k).max(0), k.max(0));
        let r = c.is_gt(shape.0, &c.int(i));
        let s = c.is_gt(shape.1, &c.int(j));
        if r == Some(false) || s == Some(false) {
            continue;
        }
        if r != Some(true) || s != Some(true) {
            return Ok(None);
        }
        let i = usize::try_from(i)
            .map_err(|_| Error::Index("formula band offset is too large".into()))?;
        let j = usize::try_from(j)
            .map_err(|_| Error::Index("formula band offset is too large".into()))?;
        let value = apply(c, lambda, i, j)?;
        if !value.is_zero() {
            bands.push((k, Band::Constant(value)));
        }
    }
    Ok(Some(bands))
}

fn apply(c: &Context, lambda: &Expr, i: usize, j: usize) -> Result<Expr> {
    let value = c.lambda_call(lambda, &[c.int(i as i64), c.int(j as i64)])?;
    scalar(c, &value)?;
    Ok(value)
}

pub(super) fn entry(c: &Context, args: &[Expr], i: usize, j: usize) -> Result<Expr> {
    let condition = symbolic::entry_bounds(c, &args[0], &args[1], i, j)?;
    if condition == c.boolean(false) {
        return Err(Error::Index("matrix index outside its domain".into()));
    }
    let window = structure::bounds(&args[3], &args[4])?;
    let value = if !window.contains(j as i64 - i as i64) {
        c.zero()
    } else if let Some(axis) = Axis::from_tag(&args[5]) {
        let key = axis.key(c, &c.int(i as i64), &c.int(j as i64))?;
        let value = c.lambda_call1(&args[6], &key)?;
        scalar(c, &value)?;
        value
    } else {
        apply(c, &args[2], i, j)?
    };
    symbolic::guard(c, &value, &condition)
}

pub(super) fn transform(
    c: &Context,
    args: &[Expr],
    transpose: bool,
    f: impl FnOnce(&Expr) -> Expr,
) -> Result<Expr> {
    let (m, n) = if transpose {
        (&args[1], &args[0])
    } else {
        (&args[0], &args[1])
    };
    let (signature, body) = c.lambda_parts(&args[2])?;
    let signature = if transpose {
        let [i, j] = signature.args() else {
            return Err(Error::Type("matrix formula must take two indices".into()));
        };
        c.tuple_(vec![j.clone(), i.clone()])
    } else {
        signature
    };
    from_formula(c, (m, n), &c.lambda_new(&signature, &f(&body))?)
}
