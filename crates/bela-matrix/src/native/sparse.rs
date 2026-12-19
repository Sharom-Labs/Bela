//! Sparse matrices and bands use the same canonical offset/run layout.
use super::*;
use std::collections::{BTreeMap, BTreeSet};

const BAND_LIMIT: usize = 64;

#[derive(Clone, Copy)]
pub(super) struct Geometry {
    pub rows: usize,
    pub cols: usize,
}

impl Geometry {
    pub fn new(rows: usize, cols: usize) -> Result<Self> {
        if i64::try_from(rows.max(cols)).is_err() {
            return Err(Error::Shape("matrix dimension overflow".into()));
        }
        Ok(Self { rows, cols })
    }

    fn select_sparse(self, count: u128, offsets: usize) -> bool {
        let area = self.rows as u128 * self.cols as u128;
        (count <= MAX_ENTRIES as u128 && 4 * count <= area)
            || (offsets <= BAND_LIMIT && 2 * count <= area)
    }

    // Absolute starting row and length of this diagonal, if present.
    fn band(self, offset: i64) -> Option<(usize, usize)> {
        let i = usize::try_from(offset.saturating_neg().max(0)).ok()?;
        let j = usize::try_from(offset.max(0)).ok()?;
        let length = self.rows.checked_sub(i)?.min(self.cols.checked_sub(j)?);
        (length > 0).then_some((i, length))
    }
}

fn offset(i: usize, j: usize) -> i64 {
    j as i64 - i as i64
}

fn column(row: usize, offset: i64) -> usize {
    (row as i64 + offset) as usize
}

#[derive(Clone)]
struct Run {
    start: usize,
    len: usize,
    value: Expr,
}

type Bands = BTreeMap<i64, Vec<Run>>;

fn push(runs: &mut Vec<Run>, start: usize, len: usize, value: Expr) {
    if len == 0 || value.is_zero() {
        return;
    }
    if let Some(previous) = runs.last_mut()
        && previous.start + previous.len == start
        && previous.value == value
    {
        previous.len += len;
    } else {
        runs.push(Run { start, len, value });
    }
}

fn encode(c: &Context, shape: Geometry, bands: Bands) -> Expr {
    let payload = bands
        .into_iter()
        .map(|(offset, runs)| {
            let runs = runs
                .into_iter()
                .map(|run| {
                    c.tuple_(vec![
                        c.int(run.start as i64),
                        c.int(run.len as i64),
                        run.value,
                    ])
                })
                .collect();
            c.tuple_(vec![c.int(offset), c.tuple_(runs)])
        })
        .collect();
    make(
        c,
        Head::NativeSparseMatrix,
        vec![
            c.int(shape.rows as i64),
            c.int(shape.cols as i64),
            c.tuple_(payload),
        ],
    )
}

fn from_bands(c: &Context, shape: Geometry, bands: Bands) -> Result<Expr> {
    let n = shape.rows.min(shape.cols);
    if bands.is_empty() {
        return if n == 0 {
            from_entries(c, shape.rows, shape.cols, vec![])
        } else {
            diagonal_payload(c, shape.rows, shape.cols, c.zero())
        };
    }
    if bands.len() == 1
        && let Some(runs) = bands.get(&0)
    {
        if let [run] = runs.as_slice()
            && run.len == n
        {
            return diagonal_payload(c, shape.rows, shape.cols, run.value.clone());
        }
        if n <= MAX_ENTRIES {
            let mut diag = vec![c.zero(); n];
            for run in runs {
                diag[run.start..run.start + run.len].fill(run.value.clone());
            }
            return diagonal_entries(c, shape.rows, shape.cols, diag);
        }
        return Ok(encode(c, shape, bands));
    }
    let count = bands.values().flatten().map(|r| r.len as u128).sum();
    if shape.select_sparse(count, bands.len()) {
        return Ok(encode(c, shape, bands));
    }
    let mut entries = zero_entries(c, shape.rows, shape.cols)?;
    for (offset, runs) in bands {
        for run in runs {
            for i in run.start..run.start + run.len {
                entries[i * shape.cols + column(i, offset)] = run.value.clone();
            }
        }
    }
    from_entries(c, shape.rows, shape.cols, entries)
}

pub(super) fn from_diagonal(c: &Context, shape: Geometry, values: Vec<Expr>) -> Expr {
    let mut runs = Vec::new();
    for (i, value) in values.into_iter().enumerate() {
        push(&mut runs, i, 1, value);
    }
    encode(c, shape, BTreeMap::from([(0, runs)]))
}

pub(super) fn from_cells(
    c: &Context,
    shape: Geometry,
    cells: impl IntoIterator<Item = ((usize, usize), Expr)>,
) -> Result<Expr> {
    // Cells are visited in row order, hence also in order along each band.
    let mut bands = BTreeMap::new();
    for ((i, j), value) in cells {
        if !value.is_zero() {
            push(bands.entry(offset(i, j)).or_default(), i, 1, value);
        }
    }
    from_bands(c, shape, bands)
}

pub(super) fn compact(c: &Context, shape: Geometry, data: &[Expr]) -> Option<Expr> {
    if data.is_empty() {
        return None;
    }
    let mut offsets = BTreeSet::new();
    let mut count = 0;
    for (k, v) in data.iter().enumerate() {
        if !v.is_zero() {
            count += 1;
            if offsets.len() <= BAND_LIMIT {
                offsets.insert(offset(k / shape.cols, k % shape.cols));
            }
        }
    }
    if !shape.select_sparse(count, offsets.len()) {
        return None;
    }
    let mut bands = BTreeMap::new();
    for (k, v) in data.iter().enumerate().filter(|(_, v)| !v.is_zero()) {
        let row = k / shape.cols;
        push(
            bands.entry(offset(row, k % shape.cols)).or_default(),
            row,
            1,
            v.clone(),
        );
    }
    Some(encode(c, shape, bands))
}

// Compute exactly the same density and capped offset set on a repeated tile,
// without visiting the expanded cells. Only enumerate cells if sparse wins.
pub(super) fn from_tile(c: &Context, shape: Geometry, tile: Tile<'_>) -> Option<Result<Expr>> {
    let mut offsets = BTreeSet::new();
    let mut count = 0;
    for i in 0..shape.rows.min(tile.rows) {
        for j in 0..shape.cols.min(tile.cols) {
            if tile.get(i, j).is_zero() {
                continue;
            }
            let (r, s) = (
                (shape.rows - i - 1) / tile.rows + 1,
                (shape.cols - j - 1) / tile.cols + 1,
            );
            count += r as u128 * s as u128;
            if offsets.len() <= BAND_LIMIT {
                if r.max(s) > BAND_LIMIT {
                    // For one fixed coordinate these are distinct offsets.
                    offsets.extend(0..=BAND_LIMIT as i64);
                } else {
                    'offsets: for x in (i..shape.rows).step_by(tile.rows) {
                        for y in (j..shape.cols).step_by(tile.cols) {
                            offsets.insert(offset(x, y));
                            if offsets.len() > BAND_LIMIT {
                                break 'offsets;
                            }
                        }
                    }
                }
            }
        }
    }
    if !shape.select_sparse(count, offsets.len()) {
        return None;
    }
    if count > MAX_ENTRIES as u128 {
        return Some(Err(Error::Unsupported(
            "sparse fill exceeds the entry limit".into(),
        )));
    }
    let mut cells = BTreeMap::new();
    for i in 0..shape.rows.min(tile.rows) {
        for j in 0..shape.cols.min(tile.cols) {
            let value = tile.get(i, j);
            if value.is_zero() {
                continue;
            }
            for x in (i..shape.rows).step_by(tile.rows) {
                for y in (j..shape.cols).step_by(tile.cols) {
                    cells.insert((x, y), value.clone());
                }
            }
        }
    }
    Some(from_cells(c, shape, cells))
}

pub enum Band {
    Constant(Expr),
    Entries(Vec<Expr>),
}

pub fn banded(c: &Context, (rows, cols): (usize, usize), bands: Vec<(i64, Band)>) -> Result<Expr> {
    let shape = Geometry::new(rows, cols)?;
    let mut result = BTreeMap::new();
    let mut seen = BTreeSet::new();
    for (offset, band) in bands {
        let (start, len) = shape
            .band(offset)
            .ok_or_else(|| Error::Shape("band offset is outside the matrix shape".into()))?;
        if !seen.insert(offset) {
            return Err(Error::InvalidArgument(
                "duplicate matrix band offset".into(),
            ));
        }
        let mut runs = Vec::new();
        match band {
            Band::Constant(value) => {
                scalar(c, &value)?;
                push(&mut runs, start, len, value);
            }
            Band::Entries(entries) => {
                if entries.len() != len {
                    return Err(Error::Shape(
                        "band entries must match the diagonal length".into(),
                    ));
                }
                for (i, value) in entries.into_iter().enumerate() {
                    scalar(c, &value)?;
                    push(&mut runs, start + i, 1, value);
                }
            }
        }
        if !runs.is_empty() {
            result.insert(offset, runs);
        }
    }
    from_bands(c, shape, result)
}

fn int(e: &Expr) -> i64 {
    match e.as_number() {
        Some(Number::Integer(n)) => n.to_i64().unwrap(),
        _ => unreachable!("validated matrix band payload"),
    }
}

pub(super) fn get(payload: &[Expr], i: usize, j: usize) -> Option<&Expr> {
    let k = payload
        .binary_search_by_key(&offset(i, j), |b| int(&b.args()[0]))
        .ok()?;
    let runs = payload[k].args()[1].args();
    let k = runs
        .partition_point(|r| as_usize(&r.args()[0]).unwrap() <= i)
        .checked_sub(1)?;
    let r = runs[k].args();
    (i - as_usize(&r[0]).unwrap() < as_usize(&r[1]).unwrap()).then_some(&r[2])
}

fn runs(payload: &[Expr]) -> impl Iterator<Item = (i64, usize, usize, &Expr)> {
    payload.iter().flat_map(|b| {
        let offset = int(&b.args()[0]);
        b.args()[1].args().iter().map(move |r| {
            let r = r.args();
            (
                offset,
                as_usize(&r[0]).unwrap(),
                as_usize(&r[1]).unwrap(),
                &r[2],
            )
        })
    })
}

pub(super) fn for_each(
    payload: &[Expr],
    mut f: impl FnMut(usize, usize, &Expr) -> Result<()>,
) -> Result<()> {
    for (offset, start, len, value) in runs(payload) {
        for i in start..start + len {
            f(i, column(i, offset), value)?;
        }
    }
    Ok(())
}

pub(super) fn transform(
    c: &Context,
    shape: Geometry,
    payload: &[Expr],
    transpose: bool,
    f: impl Fn(&Expr) -> Expr,
) -> Result<Expr> {
    let mut bands = BTreeMap::new();
    for (offset, start, len, value) in runs(payload) {
        let value = f(value);
        if !value.is_zero() {
            let (offset, start) = if transpose {
                (-offset, column(start, offset))
            } else {
                (offset, start)
            };
            push(bands.entry(offset).or_default(), start, len, value);
        }
    }
    from_bands(c, shape, bands)
}

pub(super) fn rebuild(c: &Context, m: &Expr, n: &Expr, payload: &Expr) -> Result<Expr> {
    let (Some(rows), Some(cols), Node::Compound(Compound::Tuple, items)) =
        (as_usize(m), as_usize(n), payload.node())
    else {
        return Err(Error::Shape("invalid sparse matrix payload".into()));
    };
    let bad = || Error::Shape("invalid sparse matrix band".into());
    let shape = Geometry::new(rows, cols)?;
    let mut bands = BTreeMap::new();
    for band in items.iter() {
        let [offset, segments] = band.args() else {
            return Err(bad());
        };
        let Some(Number::Integer(offset)) = offset.as_number() else {
            return Err(bad());
        };
        let offset = offset.to_i64().ok_or_else(bad)?;
        let (origin, length) = shape.band(offset).ok_or_else(bad)?;
        if bands.contains_key(&offset) {
            return Err(bad());
        }
        let mut end = origin;
        let mut runs = Vec::new();
        for segment in segments.args() {
            let [start, len, value] = segment.args() else {
                return Err(bad());
            };
            let (Some(start), Some(len)) = (as_usize(start), as_usize(len)) else {
                return Err(bad());
            };
            end = start
                .checked_add(len)
                .filter(|&stop| start >= end && stop <= origin + length)
                .ok_or_else(bad)?;
            scalar(c, value)?;
            push(&mut runs, start, len, value.clone());
        }
        if !runs.is_empty() {
            bands.insert(offset, runs);
        }
    }
    from_bands(c, shape, bands)
}
