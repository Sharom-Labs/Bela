//! Canonical storage for a finite rectangle cut out of a repeating tile.
use super::*;

#[derive(Clone, Copy)]
pub(super) struct Tile<'a> {
    pub rows: usize,
    pub cols: usize,
    pub entries: &'a [Expr],
}

impl<'a> Tile<'a> {
    pub fn get(&self, i: usize, j: usize) -> &'a Expr {
        &self.entries[(i % self.rows) * self.cols + j % self.cols]
    }
}

// A finite word can end partway through its last period. The longest
// proper prefix which is also a suffix gives the shortest such period.
fn period(n: usize, equal: impl Fn(usize, usize) -> bool) -> usize {
    let mut prefix = vec![0; n];
    for i in 1..n {
        let mut k = prefix[i - 1];
        while k != 0 && !equal(i, k) {
            k = prefix[k - 1];
        }
        prefix[i] = k + usize::from(equal(i, k));
    }
    n - prefix[n - 1]
}

pub(super) fn compact(c: &Context, rows: usize, cols: usize, tile: Tile<'_>) -> Option<Expr> {
    if rows == 0 || cols == 0 {
        return None;
    }
    let width = cols.min(tile.cols);
    let height = rows.min(tile.rows);
    // With a known period p, the first 2p positions determine the shortest
    // period of any longer prefix (Fine–Wilf). No traversal of a large output.
    let r = period(rows.min(tile.rows.saturating_mul(2)), |a, b| {
        let start_a = a % tile.rows * tile.cols;
        let start_b = b % tile.rows * tile.cols;
        tile.entries[start_a..start_a + width] == tile.entries[start_b..start_b + width]
    });
    let s = period(cols.min(tile.cols.saturating_mul(2)), |a, b| {
        (0..height).all(|i| tile.get(i, a) == tile.get(i, b))
    });
    if (r, s) == (rows, cols) {
        return None;
    }
    let entries = (0..r)
        .flat_map(|i| (0..s).map(move |j| tile.get(i, j).clone()))
        .collect();
    Some(make(
        c,
        Head::NativePeriodicMatrix,
        vec![
            c.int(rows as i64),
            c.int(cols as i64),
            c.int(r as i64),
            c.int(s as i64),
            c.tuple_(entries),
        ],
    ))
}

pub(super) fn from_tile(c: &Context, rows: usize, cols: usize, tile: Tile<'_>) -> Result<Expr> {
    if tile.rows == 0
        || tile.cols == 0
        || tile.rows.checked_mul(tile.cols) != Some(tile.entries.len())
    {
        return Err(Error::Shape(
            "matrix fill pattern must be a nonempty rectangle".into(),
        ));
    }
    if i64::try_from(rows.max(cols)).is_err() {
        return Err(Error::Shape("matrix dimension overflow".into()));
    }
    for entry in tile.entries {
        scalar(c, entry)?;
    }
    if rows == 0 || cols == 0 {
        return from_entries(c, rows, cols, vec![]);
    }
    let mut diagonal = true;
    let mut zero = true;
    'tile: for i in 0..rows.min(tile.rows) {
        for j in 0..cols.min(tile.cols) {
            if tile.get(i, j).is_zero() {
                continue;
            }
            zero = false;
            // A nonzero tile cell repeated on either axis necessarily
            // produces an off-diagonal entry somewhere in the rectangle.
            if i != j || rows - i > tile.rows || cols - j > tile.cols {
                diagonal = false;
                break 'tile;
            }
        }
    }
    if zero {
        return diagonal_payload(c, rows, cols, c.zero());
    }
    if diagonal {
        return diagonal_entries(
            c,
            rows,
            cols,
            (0..rows.min(cols))
                .map(|i| tile.get(i, i).clone())
                .collect(),
        );
    }
    if let Some(value) = sparse::from_tile(c, Geometry { rows, cols }, tile) {
        return value;
    }
    if let Some(value) = compact(c, rows, cols, tile) {
        return Ok(value);
    }
    // No compression means the requested rectangle is no larger than
    // the supplied tile along either axis.
    from_entries(
        c,
        rows,
        cols,
        (0..rows)
            .flat_map(|i| (0..cols).map(move |j| tile.get(i, j).clone()))
            .collect(),
    )
}
