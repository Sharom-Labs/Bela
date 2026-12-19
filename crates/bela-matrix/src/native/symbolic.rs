//! Structured matrices whose dimensions are nonnegative integer expressions.
use super::*;
use std::collections::BTreeMap;

pub fn validate_shape(c: &Context, shape: (&Expr, &Expr)) -> Result<Option<(usize, usize)>> {
    let dimension = |e: &Expr| -> Result<Option<usize>> {
        scalar(c, e)?;
        if let Some(n) = as_usize(e) {
            return Ok(Some(n));
        }
        if matches!(e.as_number(), Some(Number::Integer(_))) {
            return Err(Error::Shape(
                "matrix dimension is negative or too large".into(),
            ));
        }
        if ask(e, Fact::Integer) != Some(true) || ask(e, Fact::Nonnegative) != Some(true) {
            return Err(Error::Shape(
                "matrix dimensions must be provably nonnegative integers".into(),
            ));
        }
        Ok(None)
    };
    let m = dimension(shape.0)?;
    let n = dimension(shape.1)?;
    Ok(m.zip(n))
}

pub fn filled_sized(c: &Context, shape: (&Expr, &Expr), pattern: Vec<Vec<Expr>>) -> Result<Expr> {
    if let Some(shape) = validate_shape(c, shape)? {
        return filled(c, shape, pattern);
    }
    let (m, n) = (pattern.len(), pattern.first().map_or(0, Vec::len));
    if n == 0 || pattern.iter().any(|row| row.len() != n) {
        return Err(Error::Shape(
            "matrix fill pattern must be a nonempty rectangle".into(),
        ));
    }
    let mut rows = Vec::with_capacity(m);
    for row in pattern {
        for value in &row {
            scalar(c, value)?;
        }
        rows.push(c.tuple_(row));
    }
    Ok(make(
        c,
        Head::NativeSymbolicFill,
        vec![shape.0.clone(), shape.1.clone(), c.tuple_(rows)],
    ))
}

pub fn banded_sized(c: &Context, shape: (&Expr, &Expr), bands: Vec<(i64, Band)>) -> Result<Expr> {
    if let Some(shape) = validate_shape(c, shape)? {
        return banded(c, shape, bands);
    }
    let mut values = BTreeMap::new();
    let mut bounds = vec![c.boolean(true)];
    for (offset, band) in bands {
        let Some(before) = offset.checked_neg().map(|n| n.max(0)) else {
            return Err(Error::Shape("band offset is too large".into()));
        };
        let after = offset.max(0);
        let remaining_rows = c.sub(shape.0, &c.int(before))?;
        let remaining_cols = c.sub(shape.1, &c.int(after))?;
        let value = match band {
            Band::Constant(value) => {
                scalar(c, &value)?;
                value
            }
            Band::Entries(entries) => {
                let len = c.int(entries.len() as i64);
                let short = c.relational(Compound::Equality, &remaining_rows, &len)?;
                let wide = c.relational(Compound::Equality, &remaining_cols, &len)?;
                let exact = c.and_or(false, vec![short, wide])?;
                let long_enough = c.and_or(
                    true,
                    vec![
                        exact,
                        c.relational(Compound::GreaterThan, &remaining_rows, &len)?,
                        c.relational(Compound::GreaterThan, &remaining_cols, &len)?,
                    ],
                )?;
                if long_enough != c.boolean(true) {
                    return Err(Error::Shape(
                        "band sequence requires a provable matching diagonal length".into(),
                    ));
                }
                for value in &entries {
                    scalar(c, value)?;
                }
                c.tuple_(entries)
            }
        };
        bounds.push(c.relational(Compound::StrictGreaterThan, &remaining_rows, &c.zero())?);
        bounds.push(c.relational(Compound::StrictGreaterThan, &remaining_cols, &c.zero())?);
        if values.insert(offset, value).is_some() {
            return Err(Error::InvalidArgument(
                "duplicate matrix band offset".into(),
            ));
        }
    }
    let guard = c.and_or(true, bounds)?;
    if guard == c.boolean(false) {
        return Err(Error::Shape(
            "band offset is outside the matrix shape".into(),
        ));
    }
    let payload = c.tuple_(
        values
            .into_iter()
            .map(|(k, v)| c.tuple_(vec![c.int(k), v]))
            .collect(),
    );
    Ok(make(
        c,
        Head::NativeSymbolicBand,
        vec![shape.0.clone(), shape.1.clone(), payload, guard],
    ))
}

pub fn identity_sized(c: &Context, dim: &Expr) -> Result<Expr> {
    if let Some((dim, _)) = validate_shape(c, (dim, dim))? {
        return identity(c, dim);
    }
    if ask(dim, Fact::Positive) != Some(true) {
        return Err(Error::Shape(
            "symbolic identity dimension must be provably positive".into(),
        ));
    }
    banded_sized(c, (dim, dim), vec![(0, Band::Constant(c.one()))])
}

pub(super) fn matrix_parts(e: &Expr) -> Option<(Head, &[Expr])> {
    match parts(e) {
        Some(x @ (Head::NativeSymbolicFill | Head::NativeSymbolicBand, _)) => Some(x),
        _ => None,
    }
}

pub(super) fn guard(c: &Context, value: &Expr, condition: &Expr) -> Result<Expr> {
    if *condition == c.boolean(true) {
        Ok(value.clone())
    } else if *condition == c.boolean(false) {
        Err(Error::Index("index outside its domain".into()))
    } else {
        Ok(make(
            c,
            Head::MatrixEntryGuard,
            vec![value.clone(), condition.clone()],
        ))
    }
}

pub(super) fn entry_bounds(c: &Context, m: &Expr, n: &Expr, i: usize, j: usize) -> Result<Expr> {
    let i = i64::try_from(i).map_err(|_| Error::Index("matrix index too large".into()))?;
    let j = i64::try_from(j).map_err(|_| Error::Index("matrix index too large".into()))?;
    c.and_or(
        true,
        vec![
            c.relational(Compound::StrictGreaterThan, m, &c.int(i))?,
            c.relational(Compound::StrictGreaterThan, n, &c.int(j))?,
        ],
    )
}

pub(super) fn entry(c: &Context, kind: Head, a: &[Expr], i: usize, j: usize) -> Result<Expr> {
    let mut condition = entry_bounds(c, &a[0], &a[1], i, j)?;
    let value = if kind == Head::NativeSymbolicFill {
        let pattern = a[2].args();
        let row = pattern[i % pattern.len()].args();
        row[j % row.len()].clone()
    } else {
        condition = c.and_or(true, vec![condition, a[3].clone()])?;
        let offset = j as i64 - i as i64;
        let bands = a[2].args();
        match bands.binary_search_by_key(&offset, |b| key(&b.args()[0]).unwrap()) {
            Ok(k) => {
                let band = &bands[k].args()[1];
                match band.node() {
                    Node::Compound(Compound::Tuple, xs) => xs
                        .get(i.min(j))
                        .cloned()
                        .ok_or_else(|| Error::Index("matrix index out of bounds".into()))?,
                    _ => band.clone(),
                }
            }
            Err(_) => c.zero(),
        }
    };
    guard(c, &value, &condition)
}

fn key(e: &Expr) -> Result<i64> {
    if let Some(Number::Integer(n)) = e.as_number()
        && let Some(n) = n.to_i64()
    {
        Ok(n)
    } else {
        Err(Error::Shape("invalid band offset".into()))
    }
}

fn transform_bands(
    c: &Context,
    shape: (&Expr, &Expr),
    payload: &Expr,
    transpose: bool,
    f: impl Fn(&Expr) -> Expr,
) -> Result<Expr> {
    let bands = payload
        .args()
        .iter()
        .map(|pair| {
            let [offset, value] = pair.args() else {
                return Err(Error::Shape("invalid symbolic band payload".into()));
            };
            let k = key(offset)?;
            let k = if transpose {
                k.checked_neg()
                    .ok_or_else(|| Error::Shape("band offset is too large".into()))?
            } else {
                k
            };
            let band = match value.node() {
                Node::Compound(Compound::Tuple, xs) => Band::Entries(xs.iter().map(&f).collect()),
                _ => Band::Constant(f(value)),
            };
            Ok((k, band))
        })
        .collect::<Result<_>>()?;
    banded_sized(c, shape, bands)
}

pub(super) fn transform(
    c: &Context,
    kind: Head,
    args: &[Expr],
    transpose: bool,
    f: impl Fn(&Expr) -> Expr,
) -> Result<Expr> {
    let (m, n) = (&args[0], &args[1]);
    let shape = if transpose { (n, m) } else { (m, n) };
    if kind == Head::NativeSymbolicBand {
        return transform_bands(c, shape, &args[2], transpose, f);
    }
    let rows = args[2].args();
    let pattern = if transpose {
        (0..rows[0].args().len())
            .map(|j| rows.iter().map(|row| f(&row.args()[j])).collect())
            .collect()
    } else {
        rows.iter()
            .map(|row| row.args().iter().map(&f).collect())
            .collect()
    };
    filled_sized(c, shape, pattern)
}
