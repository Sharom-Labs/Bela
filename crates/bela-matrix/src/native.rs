//! Concrete immutable matrices for the native dialect. Storage is canonical
//! for a given shape and scalar entries, so the constructor cannot affect
//! structural equality or hashing.
use bela_core::assume::{Fact, ask};
use bela_core::ext::{ExtFamily, ExtHead, families::NATIVE_MATRIX, flags};
use bela_core::matrix_data::Matrix;
use bela_core::{Compound, Context, Error, Expr, Node, Number, Result};

mod algebra;
mod calculus;
pub use algebra::{
    add, adjugate, det, inverse, is_invertible, multiply, negate, norm, power, scale, trace,
};
pub use calculus::{hessian, jacobian};
mod factors;
mod formula;
pub use factors::{cholesky, diagonalize, jordan_form, lu, qr};
pub use formula::{from_formula, tabulate};
mod periodic;
mod rank;
pub use rank::{rank, row_reduce};
mod spaces;
mod sparse;
pub use spaces::{
    Eigenspace, Space, basis, column_space, eigenspaces, null_space, row_space, space_contains,
};
mod spectral;
pub use spectral::{characteristic_polynomial, eigenvalues, is_diagonalizable, minimal_polynomial};
mod symbolic;
use periodic::Tile;
use sparse::Geometry;
pub use sparse::{Band, banded};
use std::collections::BTreeMap;
pub use symbolic::{banded_sized, filled_sized, identity_sized, validate_shape};

pub fn from_rows(c: &Context, rows: Vec<Vec<Expr>>) -> Result<Expr> {
    let m = rows.len();
    let n = rows.first().map_or(0, Vec::len);
    if rows.iter().any(|r| r.len() != n) {
        return Err(Error::Shape(
            "matrix rows must all have the same length".into(),
        ));
    }
    from_entries(c, m, n, rows.into_iter().flatten().collect())
}

pub fn from_matrix(c: &Context, m: Matrix) -> Result<Expr> {
    from_entries(c, m.rows, m.cols, m.data)
}

/// Take an immutable native snapshot of an explicit dialect matrix.
pub fn from_dialect(c: &Context, e: &Expr) -> Result<Expr> {
    c.check_owned(e)?;
    from_matrix(c, bela_core::matrix_node::to_matrix(e)?)
}

/// Materialize a native view as an immutable explicit dialect matrix.
pub fn to_dialect(c: &Context, e: &Expr) -> Result<Expr> {
    Ok(bela_core::matrix_node::from_matrix(c, &to_dense(c, e)?))
}

fn from_entries(c: &Context, m: usize, n: usize, data: Vec<Expr>) -> Result<Expr> {
    if m.checked_mul(n) != Some(data.len()) || i64::try_from(m.max(n)).is_err() {
        return Err(Error::Shape("invalid explicit matrix shape".into()));
    }
    for entry in &data {
        scalar(c, entry)?;
    }
    let diagonal_size = m.min(n);
    if diagonal_size != 0
        && data
            .iter()
            .enumerate()
            .all(|(k, e)| k / n == k % n || e.is_zero())
    {
        let values = data
            .into_iter()
            .step_by(n + 1)
            .take(diagonal_size)
            .collect();
        return diagonal_entries(c, m, n, values);
    }
    if let Some(value) = sparse::compact(c, Geometry { rows: m, cols: n }, &data) {
        return Ok(value);
    }
    if let Some(value) = periodic::compact(
        c,
        m,
        n,
        Tile {
            rows: m,
            cols: n,
            entries: &data,
        },
    ) {
        return Ok(value);
    }
    if m == n && n > 1 && (0..n).all(|i| (i + 1..n).all(|j| data[i * n + j] == data[j * n + i])) {
        let packed = (0..n)
            .flat_map(|i| data[i * n + i..(i + 1) * n].iter().cloned())
            .collect();
        return Ok(make(
            c,
            Head::NativeSymmetricMatrix,
            vec![c.int(n as i64), c.int(n as i64), c.tuple_(packed)],
        ));
    }
    Ok(make(
        c,
        Head::NativeMatrix,
        vec![c.int(m as i64), c.int(n as i64), c.tuple_(data)],
    ))
}

fn diagonal_payload(c: &Context, m: usize, n: usize, value: Expr) -> Result<Expr> {
    let rows = i64::try_from(m).map_err(|_| Error::Shape("matrix dimension overflow".into()))?;
    let cols = i64::try_from(n).map_err(|_| Error::Shape("matrix dimension overflow".into()))?;
    Ok(make(
        c,
        Head::NativeDiagonalMatrix,
        vec![c.int(rows), c.int(cols), value],
    ))
}

fn diagonal_entries(c: &Context, m: usize, n: usize, values: Vec<Expr>) -> Result<Expr> {
    if m.min(n) != values.len() {
        return Err(Error::Shape("invalid matrix diagonal length".into()));
    }
    let Some(first) = values.first() else {
        return from_entries(c, m, n, vec![]);
    };
    for value in &values {
        scalar(c, value)?;
    }
    let payload = if values.iter().all(|e| e == first) {
        first.clone()
    } else if values.len() > MAX_ENTRIES {
        return Ok(sparse::from_diagonal(c, Geometry::new(m, n)?, values));
    } else {
        c.tuple_(values)
    };
    diagonal_payload(c, m, n, payload)
}

pub fn filled(c: &Context, (rows, cols): (usize, usize), pattern: Vec<Vec<Expr>>) -> Result<Expr> {
    let m = pattern.len();
    let n = pattern.first().map_or(0, Vec::len);
    if pattern.iter().any(|r| r.len() != n) {
        return Err(Error::Shape(
            "matrix fill pattern must be a nonempty rectangle".into(),
        ));
    }
    let entries: Vec<_> = pattern.into_iter().flatten().collect();
    periodic::from_tile(
        c,
        rows,
        cols,
        Tile {
            rows: m,
            cols: n,
            entries: &entries,
        },
    )
}

pub(super) fn rebuild_periodic(
    c: &Context,
    m: &Expr,
    n: &Expr,
    r: &Expr,
    s: &Expr,
    data: &Expr,
) -> Result<Expr> {
    let (Some(m), Some(n), Some(r), Some(s), Node::Compound(Compound::Tuple, entries)) = (
        as_usize(m),
        as_usize(n),
        as_usize(r),
        as_usize(s),
        data.node(),
    ) else {
        return Err(Error::Shape("invalid periodic matrix payload".into()));
    };
    periodic::from_tile(
        c,
        m,
        n,
        Tile {
            rows: r,
            cols: s,
            entries,
        },
    )
}

pub fn identity(c: &Context, n: usize) -> Result<Expr> {
    if n == 0 {
        from_entries(c, 0, 0, vec![])
    } else {
        diagonal_payload(c, n, n, c.one())
    }
}

pub fn diagonal(c: &Context, values: Vec<Expr>) -> Result<Expr> {
    if !values.iter().any(is_matrix) {
        return diagonal_entries(c, values.len(), values.len(), values);
    }
    let mut placed = Vec::with_capacity(values.len());
    let (mut row, mut col) = (0usize, 0usize);
    for value in values {
        let (rows, cols) = if is_matrix(&value) {
            shape(c, &value)?
        } else {
            (1, 1)
        };
        placed.push((row, col, value));
        row = row
            .checked_add(rows)
            .ok_or_else(|| Error::Shape("matrix dimension overflow".into()))?;
        col = col
            .checked_add(cols)
            .ok_or_else(|| Error::Shape("matrix dimension overflow".into()))?;
    }
    assemble(c, (row, col), placed)
}

pub(super) fn rebuild(c: &Context, kind: Head, m: &Expr, n: &Expr, data: &Expr) -> Result<Expr> {
    let (Some(m), Some(n)) = (as_usize(m), as_usize(n)) else {
        return Err(Error::Shape("invalid explicit matrix shape".into()));
    };
    match (kind, data.node()) {
        (Head::NativeMatrix, Node::Compound(Compound::Tuple, xs)) => {
            from_entries(c, m, n, xs.to_vec())
        }
        (Head::NativeSymmetricMatrix, Node::Compound(Compound::Tuple, xs))
            if m == n && n.checked_mul(n + 1).map(|l| l / 2) == Some(xs.len()) =>
        {
            let data = (0..n)
                .flat_map(|i| (0..n).map(move |j| symmetric_get(xs, n, i, j).clone()))
                .collect();
            from_entries(c, m, n, data)
        }
        (Head::NativeDiagonalMatrix, Node::Compound(Compound::Tuple, xs)) => {
            diagonal_entries(c, m, n, xs.to_vec())
        }
        (Head::NativeDiagonalMatrix, _) if m.min(n) != 0 => {
            scalar(c, data)?;
            diagonal_payload(c, m, n, data.clone())
        }
        _ => Err(Error::Shape("invalid explicit matrix payload".into())),
    }
}

pub fn is_matrix(e: &Expr) -> bool {
    symbolic::matrix_parts(e).is_some()
        || matches!(
            parts(e),
            Some((
                Head::NativeMatrix
                    | Head::NativeDiagonalMatrix
                    | Head::NativePeriodicMatrix
                    | Head::NativeSparseMatrix
                    | Head::NativeFormulaMatrix
                    | Head::NativeSymmetricMatrix,
                _
            ))
        )
}

/// Read row-major upper-triangle storage, including its main diagonal.
fn symmetric_get(data: &[Expr], n: usize, i: usize, j: usize) -> &Expr {
    let (i, j) = (i.min(j), i.max(j));
    &data[i * n - i * i.saturating_sub(1) / 2 + (j - i)]
}

#[derive(Clone, Copy)]
enum Storage<'a> {
    Dense(&'a [Expr]),
    Symmetric(&'a [Expr]),
    Periodic(Tile<'a>),
    Sparse(&'a [Expr]),
    Diagonal(&'a [Expr]),
    UniformDiagonal(&'a Expr),
}

struct View<'a> {
    rows: usize,
    cols: usize,
    storage: Storage<'a>,
}

impl<'a> View<'a> {
    fn new(c: &Context, a: &'a Expr) -> Result<Self> {
        c.check_owned(a)?;
        let (m, n, storage) = match parts(a) {
            Some((Head::NativeMatrix, [m, n, data])) => (m, n, Storage::Dense(data.args())),
            Some((Head::NativeSymmetricMatrix, [m, n, data])) => {
                (m, n, Storage::Symmetric(data.args()))
            }
            Some((Head::NativeSparseMatrix, [m, n, data])) => (m, n, Storage::Sparse(data.args())),
            Some((Head::NativeDiagonalMatrix, [m, n, data])) => {
                let storage = match data.node() {
                    Node::Compound(Compound::Tuple, xs) => Storage::Diagonal(xs),
                    _ => Storage::UniformDiagonal(data),
                };
                (m, n, storage)
            }
            Some((Head::NativePeriodicMatrix, [m, n, r, s, data])) => (
                m,
                n,
                Storage::Periodic(Tile {
                    rows: as_usize(r).unwrap(),
                    cols: as_usize(s).unwrap(),
                    entries: data.args(),
                }),
            ),
            _ if is_matrix(a) => {
                return Err(Error::Unsupported(
                    "operation needs concrete matrix dimensions".into(),
                ));
            }
            _ => return Err(Error::Type("expected a native Matrix".into())),
        };
        Ok(Self {
            rows: as_usize(m).unwrap(),
            cols: as_usize(n).unwrap(),
            storage,
        })
    }

    fn index(i: usize, limit: usize) -> Result<()> {
        if i < limit {
            Ok(())
        } else {
            Err(Error::Index("matrix index out of bounds".into()))
        }
    }

    fn get(&self, c: &Context, i: usize, j: usize) -> Expr {
        match self.storage {
            Storage::Dense(xs) => xs[i * self.cols + j].clone(),
            Storage::Symmetric(xs) => symmetric_get(xs, self.cols, i, j).clone(),
            Storage::Periodic(tile) => tile.get(i, j).clone(),
            Storage::Sparse(payload) => sparse::get(payload, i, j)
                .cloned()
                .unwrap_or_else(|| c.zero()),
            Storage::Diagonal(xs) if i == j => xs[i].clone(),
            Storage::UniformDiagonal(x) if i == j => x.clone(),
            _ => c.zero(),
        }
    }

    fn for_each_stored(&self, mut f: impl FnMut(usize, usize, &Expr) -> Result<()>) -> Result<()> {
        match self.storage {
            Storage::Dense(xs) => {
                for (k, entry) in xs.iter().enumerate() {
                    if !entry.is_zero() {
                        f(k / self.cols, k % self.cols, entry)?;
                    }
                }
            }
            Storage::Symmetric(xs) => {
                for i in 0..self.rows {
                    for j in i..self.cols {
                        let entry = symmetric_get(xs, self.cols, i, j);
                        if !entry.is_zero() {
                            f(i, j, entry)?;
                            if i != j {
                                f(j, i, entry)?;
                            }
                        }
                    }
                }
            }
            Storage::Sparse(payload) => return sparse::for_each(payload, f),
            Storage::Periodic(tile) => {
                for i in 0..tile.rows {
                    for j in 0..tile.cols {
                        let value = tile.get(i, j);
                        if value.is_zero() {
                            continue;
                        }
                        for x in (i..self.rows).step_by(tile.rows) {
                            for y in (j..self.cols).step_by(tile.cols) {
                                f(x, y, value)?;
                            }
                        }
                    }
                }
            }
            Storage::Diagonal(xs) => {
                for (i, entry) in xs.iter().enumerate() {
                    if !entry.is_zero() {
                        f(i, i, entry)?;
                    }
                }
            }
            Storage::UniformDiagonal(x) if !x.is_zero() => {
                for i in 0..self.rows.min(self.cols) {
                    f(i, i, x)?;
                }
            }
            _ => {}
        }
        Ok(())
    }
}

/// The entries of a concrete native matrix as the dense matrix the shared
/// matrix kernels work on (see `docs/notes/matrix-home.md`).
pub fn to_dense(c: &Context, a: &Expr) -> Result<Matrix> {
    let view = View::new(c, a)?;
    let cols = view.cols;
    let count = view
        .rows
        .checked_mul(cols)
        .filter(|&n| n <= MAX_ENTRIES)
        .ok_or_else(|| {
            Error::Unsupported(
                "matrix too large to expand entrywise; this operation has no structured path yet"
                    .into(),
            )
        })?;
    let data = (0..count)
        .map(|k| view.get(c, k / cols, k % cols))
        .collect();
    Ok(Matrix::new(view.rows, cols, data))
}

pub fn dimensions(c: &Context, a: &Expr) -> Result<(Expr, Expr)> {
    c.check_owned(a)?;
    if is_matrix(a) {
        return Ok((a.args()[0].clone(), a.args()[1].clone()));
    }
    Err(Error::Type("expected a native Matrix".into()))
}

pub(super) fn rebuild_symbolic(c: &Context, kind: Head, args: &[Expr]) -> Result<Expr> {
    symbolic::transform(c, kind, args, false, Clone::clone)
}

pub(super) fn rebuild_formula(c: &Context, args: &[Expr]) -> Result<Expr> {
    formula::transform(c, args, false, Clone::clone)
}

pub fn guard_entry(c: &Context, value: &Expr, condition: &Expr) -> Result<Expr> {
    symbolic::guard(c, value, condition)
}

pub fn shape(c: &Context, a: &Expr) -> Result<(usize, usize)> {
    let (m, n) = dimensions(c, a)?;
    as_usize(&m)
        .zip(as_usize(&n))
        .ok_or_else(|| Error::Unsupported("operation needs concrete matrix dimensions".into()))
}

pub fn entry(c: &Context, a: &Expr, i: usize, j: usize) -> Result<Expr> {
    c.check_owned(a)?;
    if let Some((Head::NativeFormulaMatrix, args)) = parts(a) {
        return formula::entry(c, args, i, j);
    }
    if let Some((kind, args)) = symbolic::matrix_parts(a) {
        return symbolic::entry(c, kind, args, i, j);
    }
    let a = View::new(c, a)?;
    View::index(i, a.rows)?;
    View::index(j, a.cols)?;
    Ok(a.get(c, i, j))
}

fn project(n: usize, f: impl FnMut(usize) -> Expr) -> Result<Vec<Expr>> {
    if n > MAX_ENTRIES {
        return Err(Error::Unsupported(
            "matrix projection exceeds the entry limit".into(),
        ));
    }
    Ok((0..n).map(f).collect())
}

pub fn row(c: &Context, a: &Expr, i: usize) -> Result<Vec<Expr>> {
    let a = View::new(c, a)?;
    View::index(i, a.rows)?;
    project(a.cols, |j| a.get(c, i, j))
}

pub fn column(c: &Context, a: &Expr, j: usize) -> Result<Vec<Expr>> {
    let a = View::new(c, a)?;
    View::index(j, a.cols)?;
    project(a.rows, |i| a.get(c, i, j))
}

pub fn transpose(c: &Context, a: &Expr) -> Result<Expr> {
    c.check_owned(a)?;
    if let Some((Head::NativeFormulaMatrix, args)) = parts(a) {
        return formula::transform(c, args, true, Clone::clone);
    }
    if let Some((kind, args)) = symbolic::matrix_parts(a) {
        return symbolic::transform(c, kind, args, true, Clone::clone);
    }
    let m = View::new(c, a)?;
    match m.storage {
        Storage::Diagonal(_) | Storage::UniformDiagonal(_) => {
            return if m.rows == m.cols {
                Ok(a.clone())
            } else {
                diagonal_payload(c, m.cols, m.rows, a.args()[2].clone())
            };
        }
        Storage::Periodic(tile) => {
            let entries: Vec<_> = (0..tile.cols)
                .flat_map(|j| (0..tile.rows).map(move |i| tile.get(i, j).clone()))
                .collect();
            return periodic::from_tile(
                c,
                m.cols,
                m.rows,
                Tile {
                    rows: tile.cols,
                    cols: tile.rows,
                    entries: &entries,
                },
            );
        }
        Storage::Sparse(payload) => {
            return sparse::transform(
                c,
                Geometry {
                    rows: m.cols,
                    cols: m.rows,
                },
                payload,
                true,
                Clone::clone,
            );
        }
        Storage::Symmetric(_) => return Ok(a.clone()),
        Storage::Dense(_) => {}
    }
    let mut data = vec![];
    if m.cols != 0 && m.rows != 0 {
        for j in 0..m.cols {
            data.extend((0..m.rows).map(|i| m.get(c, i, j)));
        }
    }
    from_entries(c, m.cols, m.rows, data)
}

pub fn conjugate(c: &Context, a: &Expr) -> Result<Expr> {
    c.check_owned(a)?;
    if let Some((Head::NativeFormulaMatrix, args)) = parts(a) {
        return formula::transform(c, args, false, |e| c.conjugate_(e));
    }
    if let Some((kind, args)) = symbolic::matrix_parts(a) {
        return symbolic::transform(c, kind, args, false, |e| c.conjugate_(e));
    }
    let a = View::new(c, a)?;
    match a.storage {
        Storage::Sparse(payload) => sparse::transform(
            c,
            Geometry {
                rows: a.rows,
                cols: a.cols,
            },
            payload,
            false,
            |e| c.conjugate_(e),
        ),
        Storage::Symmetric(xs) => from_entries(
            c,
            a.rows,
            a.cols,
            (0..a.rows)
                .flat_map(|i| {
                    (0..a.cols).map(move |j| c.conjugate_(symmetric_get(xs, a.cols, i, j)))
                })
                .collect(),
        ),
        Storage::Dense(xs) => from_entries(
            c,
            a.rows,
            a.cols,
            xs.iter().map(|e| c.conjugate_(e)).collect(),
        ),
        Storage::Periodic(tile) => {
            let entries: Vec<_> = tile.entries.iter().map(|e| c.conjugate_(e)).collect();
            periodic::from_tile(
                c,
                a.rows,
                a.cols,
                Tile {
                    entries: &entries,
                    ..tile
                },
            )
        }
        Storage::Diagonal(xs) => diagonal_entries(
            c,
            a.rows,
            a.cols,
            xs.iter().map(|e| c.conjugate_(e)).collect(),
        ),
        Storage::UniformDiagonal(value) => diagonal_payload(c, a.rows, a.cols, c.conjugate_(value)),
    }
}

fn zero_entries(c: &Context, rows: usize, cols: usize) -> Result<Vec<Expr>> {
    let count = rows
        .checked_mul(cols)
        .filter(|&n| n <= MAX_ENTRIES)
        .ok_or_else(|| Error::Unsupported("explicit matrix exceeds the entry limit".into()))?;
    Ok(vec![c.zero(); count])
}

pub(super) fn rebuild_sparse(c: &Context, m: &Expr, n: &Expr, data: &Expr) -> Result<Expr> {
    sparse::rebuild(c, m, n, data)
}

// Keep the dense fast path for bounded grids; a few scattered contributions
// to a very large grid need space proportional to their occupied cells.
enum Assembly {
    Dense(Vec<Expr>),
    Sparse(BTreeMap<(usize, usize), Expr>),
}

impl Assembly {
    fn new(c: &Context, rows: usize, cols: usize) -> Self {
        match zero_entries(c, rows, cols) {
            Ok(entries) => Self::Dense(entries),
            Err(_) => Self::Sparse(BTreeMap::new()),
        }
    }

    fn add(&mut self, c: &Context, cols: usize, i: usize, j: usize, value: &Expr) -> Result<()> {
        if value.is_zero() {
            return Ok(());
        }
        match self {
            Self::Dense(entries) => {
                let entry = &mut entries[i * cols + j];
                *entry = if entry.is_zero() {
                    value.clone()
                } else {
                    c.add([entry.clone(), value.clone()])?
                };
            }
            Self::Sparse(entries) => {
                let key = (i, j);
                if let Some(old) = entries.get_mut(&key) {
                    *old = c.add([old.clone(), value.clone()])?;
                    if old.is_zero() {
                        entries.remove(&key);
                    }
                } else {
                    if entries.len() >= MAX_ENTRIES {
                        return Err(Error::Unsupported(
                            "sparse assembly exceeds the entry limit".into(),
                        ));
                    }
                    entries.insert(key, value.clone());
                }
            }
        }
        Ok(())
    }

    fn finish(self, c: &Context, shape: Geometry) -> Result<Expr> {
        match self {
            Self::Dense(entries) => from_entries(c, shape.rows, shape.cols, entries),
            Self::Sparse(entries) => sparse::from_cells(c, shape, entries),
        }
    }
}

fn infer_size(slot: &mut Option<usize>, size: usize) -> Result<()> {
    if slot.is_some_and(|old| old != size) {
        return Err(Error::Shape(
            "incompatible block sizes in the same row or column".into(),
        ));
    }
    *slot = Some(size);
    Ok(())
}

fn offsets(sizes: Vec<Option<usize>>) -> Result<Vec<usize>> {
    let mut out = vec![0usize];
    for size in sizes {
        let size = size.ok_or_else(|| {
            Error::Shape("cannot infer the size of an all-zero block row or column".into())
        })?;
        out.push(
            out.last()
                .unwrap()
                .checked_add(size)
                .ok_or_else(|| Error::Shape("matrix dimension overflow".into()))?,
        );
    }
    Ok(out)
}

pub fn from_blocks(c: &Context, blocks: &[Vec<Expr>]) -> Result<Expr> {
    let size = blocks.first().map_or(0, Vec::len);
    let mut heights = vec![None; blocks.len()];
    let mut widths = vec![None; size];
    let mut placed = Vec::new();
    for (i, row) in blocks.iter().enumerate() {
        if row.len() != size {
            return Err(Error::Shape(
                "block rows must all have the same length".into(),
            ));
        }
        for (j, block) in row.iter().enumerate() {
            c.check_owned(block)?;
            if *block == c.zero() {
                continue;
            }
            let block = View::new(c, block)?;
            infer_size(&mut heights[i], block.rows)?;
            infer_size(&mut widths[j], block.cols)?;
            placed.push((i, j, block));
        }
    }
    let rows = offsets(heights)?;
    let cols = offsets(widths)?;
    let (m, n) = (*rows.last().unwrap(), *cols.last().unwrap());
    let shape = Geometry::new(m, n)?;
    let mut data = Assembly::new(c, m, n);
    for (i, j, block) in placed {
        block.for_each_stored(|k, l, value| data.add(c, n, rows[i] + k, cols[j] + l, value))?;
    }
    data.finish(c, shape)
}

pub fn assemble(
    c: &Context,
    (rows, cols): (usize, usize),
    parts: Vec<(usize, usize, Expr)>,
) -> Result<Expr> {
    let shape = Geometry::new(rows, cols)?;
    let mut data = Assembly::new(c, rows, cols);
    for (i, j, value) in parts {
        if is_matrix(&value) {
            let block = View::new(c, &value)?;
            if i > rows || j > cols || block.rows > rows - i || block.cols > cols - j {
                return Err(Error::Shape(
                    "matrix assembly block does not fit the shape".into(),
                ));
            }
            block.for_each_stored(|k, l, addition| data.add(c, cols, i + k, j + l, addition))?;
        } else {
            scalar(c, &value)?;
            View::index(i, rows)?;
            View::index(j, cols)?;
            data.add(c, cols, i, j, &value)?;
        }
    }
    data.finish(c, shape)
}

const MAX_ENTRIES: usize = 1_048_576;

/// Native matrix storage tag. The expression's arguments remain the storage
/// payload; public operations use `entry`, `dimensions` or `to_dense`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u16)]
pub enum Head {
    NativeMatrix,
    NativeDiagonalMatrix,
    NativePeriodicMatrix,
    NativeSparseMatrix,
    NativeSymbolicFill,
    NativeSymbolicBand,
    MatrixEntryGuard,
    NativeFormulaMatrix,
    QrFactors,
    LuFactors,
    RowReduction,
    Subspace,
    Eigenspace,
    DiagonalFactors,
    JordanFactors,
    NativeSymmetricMatrix,
}

impl Head {
    const ALL: [Self; 16] = [
        Self::NativeMatrix,
        Self::NativeDiagonalMatrix,
        Self::NativePeriodicMatrix,
        Self::NativeSparseMatrix,
        Self::NativeSymbolicFill,
        Self::NativeSymbolicBand,
        Self::MatrixEntryGuard,
        Self::NativeFormulaMatrix,
        Self::QrFactors,
        Self::LuFactors,
        Self::RowReduction,
        Self::Subspace,
        Self::Eigenspace,
        Self::DiagonalFactors,
        Self::JordanFactors,
        Self::NativeSymmetricMatrix,
    ];
}

pub fn parts(e: &Expr) -> Option<(Head, &[Expr])> {
    match e.node() {
        Node::Compound(Compound::Ext(h), args) if h.family == NATIVE_MATRIX => {
            Some((*Head::ALL.get(usize::from(h.index))?, args))
        }
        _ => None,
    }
}

/// The definedness restriction carried by one storage or scalar guard node.
pub fn guard_condition(e: &Expr) -> Option<&Expr> {
    match parts(e)? {
        (Head::MatrixEntryGuard, [_, condition])
        | (Head::NativeSymbolicBand, [_, _, _, condition]) => Some(condition),
        _ => None,
    }
}

fn make(c: &Context, head: Head, args: Vec<Expr>) -> Expr {
    static ONCE: std::sync::Once = std::sync::Once::new();
    ONCE.call_once(|| bela_core::ext::register(NATIVE_MATRIX, &Rules));
    let flags = if head == Head::MatrixEntryGuard {
        flags::EXPR
    } else {
        flags::BASIC | flags::NOT_A_NUMBER
    };
    c.intern(Node::Compound(
        Compound::Ext(ExtHead::new(NATIVE_MATRIX, head as u16, flags)),
        args.into(),
    ))
}

fn factor_result(c: &Context, kind: Head, factors: Vec<Expr>) -> Result<Expr> {
    if factors.iter().any(|factor| !is_matrix(factor)) {
        return Err(Error::Type("expected native matrix factors".into()));
    }
    Ok(make(c, kind, factors))
}

struct Rules;
impl ExtFamily for Rules {
    fn name(&self, h: ExtHead) -> &'static str {
        match Head::ALL[usize::from(h.index)] {
            Head::MatrixEntryGuard => "VectorScalar",
            Head::QrFactors => "NativeQrFactors",
            Head::LuFactors => "NativeLuFactors",
            Head::RowReduction => "RowReduction",
            Head::Subspace => "Subspace",
            Head::Eigenspace => "Eigenspace",
            Head::DiagonalFactors => "NativeDiagonalFactors",
            Head::JordanFactors => "NativeJordanFactors",
            _ => "NativeMatrix",
        }
    }

    fn module(&self, _: ExtHead) -> Option<&'static str> {
        Some("sympy_bela.ext.native")
    }

    fn rebuild(&self, c: &Context, h: ExtHead, args: Vec<Expr>) -> Result<Expr> {
        use Head::*;
        match (Head::ALL[usize::from(h.index)], args.as_slice()) {
            (
                kind @ (NativeMatrix | NativeDiagonalMatrix | NativeSymmetricMatrix),
                [m, n, data],
            ) => rebuild(c, kind, m, n, data),
            (NativeSparseMatrix, [m, n, data]) => rebuild_sparse(c, m, n, data),
            (NativePeriodicMatrix, [m, n, r, s, data]) => rebuild_periodic(c, m, n, r, s, data),
            (kind @ NativeSymbolicFill, [_, _, _]) | (kind @ NativeSymbolicBand, [_, _, _, _]) => {
                rebuild_symbolic(c, kind, &args)
            }
            (NativeFormulaMatrix, [_, _, _, _, _, _, _]) => rebuild_formula(c, &args),
            (MatrixEntryGuard, [value, condition]) => guard_entry(c, value, condition),
            (QrFactors, [_, _]) => factor_result(c, QrFactors, args),
            (LuFactors, [_, _, _]) => factor_result(c, LuFactors, args),
            (RowReduction, [matrix, pivots])
                if is_matrix(matrix)
                    && matches!(pivots.node(), Node::Compound(Compound::Tuple, _)) =>
            {
                Ok(make(c, RowReduction, args))
            }
            (Subspace, [basis, equations])
                if matches!(basis.node(), Node::Compound(Compound::Tuple, _))
                    && is_matrix(equations) =>
            {
                Ok(make(c, Subspace, args))
            }
            (Eigenspace, [basis, equations, _, _])
                if matches!(basis.node(), Node::Compound(Compound::Tuple, _))
                    && is_matrix(equations) =>
            {
                Ok(make(c, Eigenspace, args))
            }
            (DiagonalFactors, [_, _]) => factor_result(c, DiagonalFactors, args),
            (JordanFactors, [_, _]) => factor_result(c, JordanFactors, args),
            _ => Err(Error::Type("malformed native matrix expression".into())),
        }
    }

    fn fact(&self, e: &Expr, f: Fact) -> Option<Option<bool>> {
        match parts(e)? {
            (Head::MatrixEntryGuard, [x, _]) => Some(ask(x, f)),
            _ => None,
        }
    }
}

fn as_usize(e: &Expr) -> Option<usize> {
    match e.as_number()? {
        Number::Integer(n) => n.to_i64()?.try_into().ok(),
        _ => None,
    }
}

// The field-based native algorithms must not assign a rank or spectrum to
// nonfinite data, or use commutative identities on a known noncommutative ring.
fn require_field_entries(a: &Matrix) -> Result<()> {
    use bela_core::Special;
    for entry in &a.data {
        if matches!(entry.node(), Node::Special(Special::NaN))
            || ask(entry, Fact::Finite) == Some(false)
            || ask(entry, Fact::Commutative) == Some(false)
        {
            return Err(Error::Unsupported(
                "this matrix operation needs finite commutative entries".into(),
            ));
        }
    }
    Ok(())
}

/// Validate a scalar entry without depending on any dialect or vector type.
pub fn check_scalar(c: &Context, e: &Expr) -> Result<()> {
    c.check_owned(e)?;
    if !matches!(e.node(), Node::Str(_))
        && bela_core::build::logic::is_expr(e)
        && !bela_core::matrix_node::is_matrix(e)
    {
        Ok(())
    } else {
        Err(Error::Type("expected a scalar expression".into()))
    }
}
use check_scalar as scalar;

/// A nonzero requirement shared by matrix inversion and spatial transforms.
pub fn nonzero(c: &Context, e: &Expr) -> Result<Expr> {
    if let Some(zero) = ask(&c.sub(e, &c.zero())?, Fact::Zero) {
        return Ok(c.boolean(!zero));
    }
    c.relational(Compound::Unequality, e, &c.zero())
}

pub fn formula_indices(c: &Context, names: &[&str]) -> Result<Vec<Expr>> {
    let assumptions = [(Fact::Integer, true), (Fact::Nonnegative, true)];
    names
        .iter()
        .map(|name| c.dummy(Some(name), &assumptions, None))
        .collect()
}
