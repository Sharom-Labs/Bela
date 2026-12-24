//! Explicit matrix data and storage; no dense-engine algorithms.

use crate::{Context, Error, Expr, Number};

mod callback;
mod entry_layout;
pub mod image;
mod storage;
mod stored_iterator;
mod structure;
mod zero;
pub use entry_layout::{EntryDomain, EntryLayout};
pub use storage::MatrixStorage;
pub use stored_iterator::{StoredIterator, StoredRepresentation};
pub use structure::{ElementaryOp, permutation_map};

/// The number of entries of a `rows` x `cols` matrix, which are stored one by
/// one, zeros too; `OverflowError` for more than can be stored.
pub fn entry_count(rows: usize, cols: usize) -> crate::Result<usize> {
    const MOST: usize = 1 << 27;
    rows.checked_mul(cols)
        .filter(|n| *n <= MOST)
        .ok_or_else(|| Error::Overflow(format!("a matrix of {rows} x {cols} entries is too large")))
}

/// Check that every entry comes from the same certified orthogonal value,
/// in its original ordering or transposed. The first entry is only a hint:
/// arbitrary dense matrices may contain individual entries of such a value.
pub fn orthogonal_projection(m: &Matrix) -> Option<(&Expr, bool, i8)> {
    if m.rows != m.cols || m.data.len() != m.rows.checked_mul(m.cols)? {
        return None;
    }
    let entry = m.data.first()?;
    let head = crate::ext::head(entry)?;
    let family = crate::ext::family(head.family);
    let (source, n, first, sign) = family.orthogonal_entry(entry)?;
    if n != m.rows || first != 0 || !matches!(sign, -1 | 1) {
        return None;
    }
    let mut regular = true;
    let mut transposed = true;
    for (i, x) in m.data.iter().enumerate().skip(1) {
        if crate::ext::head(x)?.family != head.family {
            return None;
        }
        let (parent, dimension, index, det) = family.orthogonal_entry(x)?;
        if parent != source || dimension != n || det != sign {
            return None;
        }
        regular &= index == i;
        transposed &= index == (i % n) * n + i / n;
        if !regular && !transposed {
            return None;
        }
    }
    Some((source, transposed && !regular, sign))
}

/// A matrix error, with SymPy's exception class and message.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum MatrixError {
    /// `NonSquareMatrixError(msg)`.
    NonSquare(String),
    /// `ShapeError(msg)`.
    Shape(String),
    /// `NonInvertibleMatrixError(msg)`.
    NonInvertible(String),
    /// `ValueError(msg)`.
    Value(String),
    /// `TypeError(msg)`.
    Type(String),
    /// `IndexError(msg)`.
    Index(String),
    /// `NonPositiveDefiniteMatrixError(msg)`.
    NonPositiveDefinite(String),
    /// `MatrixError(msg)`.
    Matrix(String),
    /// `NotImplementedError(msg)`: a path bela doesn't support yet.
    NotImplemented(String),
    /// `PrecisionExhausted(msg)` (of `sympy.core.evalf`).
    PrecisionExhausted(String),
    /// An error from the expression engine.
    Core(Error),
}

impl From<Error> for MatrixError {
    fn from(e: Error) -> Self {
        match e {
            Error::Shape(m) => MatrixError::Shape(m),
            Error::NonSquare(m) => MatrixError::NonSquare(m),
            Error::NonInvertible(m) => MatrixError::NonInvertible(m),
            e => MatrixError::Core(e),
        }
    }
}

impl From<MatrixError> for Error {
    fn from(e: MatrixError) -> Self {
        match e {
            MatrixError::NonSquare(m) => Error::NonSquare(m),
            MatrixError::Shape(m) => Error::Shape(m),
            MatrixError::NonInvertible(m) => Error::NonInvertible(m),
            MatrixError::Value(m) | MatrixError::NonPositiveDefinite(m) => {
                Error::InvalidArgument(m)
            }
            MatrixError::Type(m) => Error::Type(m),
            MatrixError::Index(m) => Error::Index(m),
            MatrixError::NotImplemented(m) => Error::NotImplemented(m),
            MatrixError::Matrix(m) | MatrixError::PrecisionExhausted(m) => {
                Error::InvalidArgument(m)
            }
            MatrixError::Core(e) => e,
        }
    }
}

impl std::fmt::Display for MatrixError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            MatrixError::NonSquare(m)
            | MatrixError::Shape(m)
            | MatrixError::NonInvertible(m)
            | MatrixError::Value(m)
            | MatrixError::Type(m)
            | MatrixError::Index(m)
            | MatrixError::NonPositiveDefinite(m)
            | MatrixError::Matrix(m)
            | MatrixError::NotImplemented(m)
            | MatrixError::PrecisionExhausted(m) => write!(f, "{m}"),
            MatrixError::Core(e) => write!(f, "{e}"),
        }
    }
}

impl std::error::Error for MatrixError {}

pub type MResult<T> = std::result::Result<T, MatrixError>;

/// A dense `rows x cols` matrix of expressions in row-major order.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Matrix {
    pub rows: usize,
    pub cols: usize,
    pub data: Vec<Expr>,
}

impl Matrix {
    /// Sparse construction from nested sequences infers no rows when every
    /// row is empty. Explicit dimensions and matrix-copy construction retain
    /// their declared shape instead.
    pub fn sparse_sequence_constructor_image(mut self) -> Self {
        if self.cols == 0 {
            self.rows = 0;
        }
        self
    }

    /// Legacy sparse literal image: False tokens represent builtin False here.
    /// Typed constructors instead preserve builtin versus symbolic provenance;
    /// flat data, matrix copies and callback images must not use this filter.
    pub fn sparse_constructor_image(mut self, c: &crate::Context) -> Self {
        for entry in &mut self.data {
            if matches!(entry.node(), crate::Node::Special(crate::Special::False)) {
                *entry = c.zero();
            }
        }
        self
    }
}

/// SymPy's `if element:` for a domain element: false only for a numeric
/// zero (`Integer(0)` or `Float(0.0)`).
pub fn falsy(e: &Expr) -> bool {
    e.as_number().is_some_and(Number::is_zero)
}

/// Whether an entry is stored in SymPy's sparse representation.
pub fn stored(e: &Expr) -> bool {
    !matches!(e.as_number(), Some(Number::Integer(i)) if i.is_zero())
}

impl Matrix {
    pub fn new(rows: usize, cols: usize, data: Vec<Expr>) -> Matrix {
        assert_eq!(data.len(), rows * cols, "matrix data length");
        Matrix { rows, cols, data }
    }

    pub fn zeros(c: &Context, rows: usize, cols: usize) -> Matrix {
        Matrix::new(rows, cols, vec![c.zero(); rows * cols])
    }

    pub fn eye(c: &Context, n: usize) -> Matrix {
        let mut m = Matrix::zeros(c, n, n);
        for i in 0..n {
            m.data[i * n + i] = c.one();
        }
        m
    }

    pub fn get(&self, i: usize, j: usize) -> &Expr {
        &self.data[i * self.cols + j]
    }

    pub fn set(&mut self, i: usize, j: usize, v: Expr) {
        let k = i * self.cols + j;
        self.data[k] = v;
    }

    /// `M[i, j] = v` on a mutable matrix: a falsy value is deleted from the
    /// sparse representation, so it reads back as `Integer(0)`.
    pub fn setitem(&mut self, c: &Context, i: usize, j: usize, v: Expr) {
        let v = if falsy(&v) { c.zero() } else { v };
        self.set(i, j, v);
    }

    pub fn is_square(&self) -> bool {
        self.rows == self.cols
    }

    pub fn row(&self, i: usize) -> &[Expr] {
        &self.data[i * self.cols..(i + 1) * self.cols]
    }

    pub fn col(&self, j: usize) -> Vec<Expr> {
        (0..self.rows).map(|i| self.get(i, j).clone()).collect()
    }

    pub fn extract(&self, rows: &[usize], cols: &[usize]) -> Matrix {
        let mut data = Vec::with_capacity(rows.len() * cols.len());
        for &i in rows {
            for &j in cols {
                data.push(self.get(i, j).clone());
            }
        }
        Matrix::new(rows.len(), cols.len(), data)
    }

    /// `M[r0:r1, c0:c1]`.
    pub fn slice(&self, r: std::ops::Range<usize>, cl: std::ops::Range<usize>) -> Matrix {
        let rows: Vec<usize> = r.collect();
        let cols: Vec<usize> = cl.collect();
        self.extract(&rows, &cols)
    }

    pub fn transpose(&self) -> Matrix {
        let mut data = Vec::with_capacity(self.data.len());
        for j in 0..self.cols {
            for i in 0..self.rows {
                data.push(self.get(i, j).clone());
            }
        }
        Matrix::new(self.cols, self.rows, data)
    }

    pub fn hstack(&self, other: &Matrix) -> Matrix {
        let cols = self.cols + other.cols;
        let mut data = Vec::with_capacity(self.rows * cols);
        for i in 0..self.rows {
            data.extend_from_slice(self.row(i));
            data.extend_from_slice(other.row(i));
        }
        Matrix::new(self.rows, cols, data)
    }

    /// `M._new(rows, cols, entries)` normalizes nothing: a constructed
    /// matrix keeps each entry as given.
    pub fn from_fn(
        rows: usize,
        cols: usize,
        mut f: impl FnMut(usize, usize) -> MResult<Expr>,
    ) -> MResult<Matrix> {
        let mut data = Vec::with_capacity(rows * cols);
        for i in 0..rows {
            for j in 0..cols {
                data.push(f(i, j)?);
            }
        }
        Ok(Matrix::new(rows, cols, data))
    }
}

impl Matrix {
    /// `M[r0:r1, c0:c1]`.
    pub fn block(&self, r0: usize, r1: usize, c0: usize, c1: usize) -> Matrix {
        let rows: Vec<usize> = (r0..r1).collect();
        let cols: Vec<usize> = (c0..c1).collect();
        self.submatrix(&rows, &cols)
    }

    /// `M[i0:, j0:] = v` (`copyin_matrix`, each entry set as `M[i, j] = x`).
    pub fn set_block(&mut self, c: &Context, i0: usize, j0: usize, v: &Matrix) {
        for i in 0..v.rows {
            for j in 0..v.cols {
                self.setitem(c, i0 + i, j0 + j, v.get(i, j).clone());
            }
        }
    }

    pub fn column(&self, j: usize) -> Matrix {
        self.block(0, self.rows, j, j + 1)
    }

    pub fn swap_rows(&mut self, a: usize, b: usize) {
        for j in 0..self.cols {
            let (x, y) = (self.get(a, j).clone(), self.get(b, j).clone());
            self.set(a, j, y);
            self.set(b, j, x);
        }
    }

    pub fn swap_cols(&mut self, a: usize, b: usize) {
        for i in 0..self.rows {
            let (x, y) = (self.get(i, a).clone(), self.get(i, b).clone());
            self.set(i, a, y);
            self.set(i, b, x);
        }
    }
}

impl Matrix {
    /// `M[rows, cols]` for index lists.
    pub fn submatrix(&self, rows: &[usize], cols: &[usize]) -> Matrix {
        let data = rows
            .iter()
            .flat_map(|&i| cols.iter().map(move |&j| self.get(i, j).clone()))
            .collect();
        Matrix::new(rows.len(), cols.len(), data)
    }
}

impl Matrix {
    /// Deprecated generic matrix mixins map every cell independently and
    /// retain arbitrary host values, unlike RepMatrix's sparse Expr mapping.
    pub fn map_cells<T, U, E>(
        cells: &[T],
        f: impl FnMut(&T) -> std::result::Result<U, E>,
    ) -> std::result::Result<Vec<U>, E> {
        cells.iter().map(f).collect()
    }
}

impl Context {
    /// An operation's result in the sparse representation: a falsy value
    /// isn't stored.
    fn sparse_value(&self, v: Expr) -> Expr {
        if falsy(&v) { self.zero() } else { v }
    }

    /// `A + B` (`SDM.add`: `binop_dict(A, B, add, pos, pos)`).
    pub fn matrix_add(&self, a: &Matrix, b: &Matrix) -> Matrix {
        let evaluate = crate::parameters::evaluate();
        self.binop(a, b, |c, x, y| match (stored(x), stored(y)) {
            (true, true) => Some(
                if evaluate
                    && let (Some(x), Some(y)) = (x.as_number(), y.as_number())
                    && x.is_exact()
                    && y.is_exact()
                    && !x.is_zero()
                    && !y.is_zero()
                    && let Some(sum) = x.add(y)
                {
                    c.number(sum)
                } else {
                    c.op_add(x, y)
                },
            ),
            (true, false) => Some(x.clone()),
            (false, true) => Some(y.clone()),
            (false, false) => None,
        })
    }

    /// `A - B` (`binop_dict(A, B, sub, pos, neg)`).
    pub fn matrix_sub(&self, a: &Matrix, b: &Matrix) -> Matrix {
        self.binop(a, b, |c, x, y| match (stored(x), stored(y)) {
            (true, true) => Some(c.op_sub(x, y)),
            (true, false) => Some(x.clone()),
            (false, true) => Some(c.neg_(y)),
            (false, false) => None,
        })
    }

    fn matrix_mul_dense_numbers(&self, a: &Matrix, b: &Matrix) -> Option<Matrix> {
        // Sparse or exceptional entries need the general path, including
        // its treatment of implicit zeros. Avoid reinterpreting rationals
        // (which can be unevaluated) or foreign Number subclasses.
        if a.cols == 0
            || a.cols != b.rows
            || !a.data.iter().chain(&b.data).all(|entry| {
                matches!(
                    entry.as_number(),
                    Some(Number::Integer(_) | Number::Float(_))
                ) && !falsy(entry)
            })
        {
            return None;
        }
        // Keep the same product and left-to-right addition precision. Only
        // materialize the final entries, not a separate Expr per product.
        let mut data = Vec::with_capacity(a.rows * b.cols);
        let mut row = vec![Number::zero(); b.cols];
        for i in 0..a.rows {
            for (k, entry) in a.row(i).iter().enumerate() {
                let left = entry.as_number().unwrap();
                for (sum, entry) in row.iter_mut().zip(b.row(k)) {
                    *sum = sum.add(&left.mul(entry.as_number().unwrap())?)?;
                }
            }
            data.extend(
                row.iter_mut()
                    .map(|n| self.number(std::mem::replace(n, Number::zero()))),
            );
        }
        Some(Matrix::new(a.rows, b.cols, data))
    }

    /// `A.multiply_elementwise(B)`, retaining zero/infinity products (#28454).
    pub fn matrix_mul_elementwise(&self, a: &Matrix, b: &Matrix) -> Matrix {
        self.binop(a, b, |c, x, y| Some(c.op_mul(x, y)))
    }

    fn binop(
        &self,
        a: &Matrix,
        b: &Matrix,
        f: impl Fn(&Context, &Expr, &Expr) -> Option<Expr>,
    ) -> Matrix {
        let data = a
            .data
            .iter()
            .zip(&b.data)
            .map(|(x, y)| match f(self, x, y) {
                Some(v) => self.sparse_value(v),
                None => self.zero(),
            })
            .collect();
        Matrix::new(a.rows, a.cols, data)
    }

    /// `M*s` (`reverse=false`) or `s*M`, including implicit `0*oo`.
    /// Zero is not an annihilator in the extended expression domain.
    pub fn matrix_scalar_mul(&self, m: &Matrix, s: &Expr, reverse: bool) -> Matrix {
        // No entries means no scalar arithmetic at all: even forming the
        // implicit zero product can raise (e.g. for a BooleanAtom).
        if m.data.is_empty() || s.is_one() {
            return m.clone();
        }
        let zero_product = if reverse {
            self.op_mul(s, &self.zero())
        } else {
            self.op_mul(&self.zero(), s)
        };
        let data = m
            .data
            .iter()
            .map(|x| {
                if !stored(x) {
                    return zero_product.clone();
                }
                let v = if reverse {
                    self.op_mul(s, x)
                } else {
                    self.op_mul(x, s)
                };
                self.sparse_value(v)
            })
            .collect();
        Matrix::new(m.rows, m.cols, data)
    }

    /// `-M`, which SymPy computes as `M*(-1)`.
    pub fn matrix_neg(&self, m: &Matrix) -> Matrix {
        self.matrix_scalar_mul(m, &self.int(-1), false)
    }

    /// `A*B` (`sdm_matmul_exraw`: each entry is `Add(*products)` over the
    /// pairs of stored entries, with the products of zero and an infinity
    /// added where they aren't zero).
    pub fn matrix_mul(&self, a: &Matrix, b: &Matrix) -> Matrix {
        if a.cols == b.rows
            && let (Some((x, xt, _)), Some((y, yt, _))) =
                (orthogonal_projection(a), orthogonal_projection(b))
            && x == y
            && (xt != yt || a.rows == 1)
        {
            return Matrix::eye(self, a.rows);
        }
        if let Some(product) = self.matrix_mul_dense_numbers(a, b) {
            return product;
        }
        let (m, o) = (a.rows, b.cols);
        let n = a.cols;
        let zero = self.zero();
        let b_row_nz: Vec<bool> = (0..b.rows).map(|k| b.row(k).iter().any(stored)).collect();
        let mut out: Vec<Option<Expr>> = vec![None; m * o];
        for i in 0..m {
            let ai = a.row(i);
            let mut lists: Vec<Vec<Expr>> = vec![Vec::new(); o];
            let mut touched = vec![false; o];
            for k in 0..n {
                let aik = &ai[k];
                if !stored(aik) || !b_row_nz[k] {
                    continue;
                }
                // All native Numbers are finite; checking `0 * Float`
                // would round and build an Expr only to discard it.
                if aik.as_number().is_some() || self.op_mul(&zero, aik) == zero {
                    for j in 0..o {
                        let bkj = b.get(k, j);
                        if stored(bkj) {
                            lists[j].push(self.op_mul(aik, bkj));
                            touched[j] = true;
                        }
                    }
                } else {
                    for j in 0..o {
                        lists[j].push(self.op_mul(aik, b.get(k, j)));
                        touched[j] = true;
                    }
                }
            }
            for k in 0..n {
                let aik = &ai[k];
                if !stored(aik) || b_row_nz[k] || aik.as_number().is_some() {
                    continue;
                }
                let z = self.op_mul(&zero, aik);
                if z != zero {
                    for j in 0..o {
                        lists[j].push(z.clone());
                        touched[j] = true;
                    }
                }
            }
            for j in 0..o {
                if touched[j] {
                    let v = self.add_(std::mem::take(&mut lists[j]));
                    if !falsy(&v) {
                        out[i * o + j] = Some(v);
                    }
                }
            }
        }
        // Infinities in B multiplying unstored entries of A.
        for k in 0..b.rows {
            for j in 0..o {
                let bkj = b.get(k, j);
                if !stored(bkj) || bkj.as_number().is_some() || self.op_mul(&zero, bkj) == zero {
                    continue;
                }
                for i in 0..m {
                    let aik = a.get(i, k);
                    if *aik == zero {
                        let cur = out[i * o + j].clone().unwrap_or_else(|| zero.clone());
                        let v = self.op_add(&cur, &self.op_mul(aik, bkj));
                        out[i * o + j] = (v != zero).then_some(v);
                    }
                }
            }
        }
        let data = out
            .into_iter()
            .map(|v| v.unwrap_or_else(|| zero.clone()))
            .collect();
        Matrix::new(m, o, data)
    }

    /// `M.trace()`: `sum(M[i, i])`.
    pub fn matrix_trace(&self, m: &Matrix) -> MResult<Expr> {
        if !m.is_square() {
            return Err(MatrixError::NonSquare(String::new()));
        }
        // Python's `sum` starts from the int 0: `0 + a` is `a.__radd__(0)`,
        // `Add(0, a)` (which keeps a Float -0.0 as 0.0), not `Integer(0) + a`.
        let mut diag = (0..m.rows).map(|i| m.get(i, i).clone());
        let Some(first) = diag.next() else {
            return Ok(self.zero());
        };
        let first = self.add_(vec![self.zero(), first]);
        Ok(diag.fold(first, |acc, x| self.op_add(&acc, &x)))
    }
}

/// The `method` of `M.det(method=...)`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DetMethod {
    Bareiss,
    Berkowitz,
    LU,
    Bird,
    Laplace,
    /// `"domain-ge"`: over the field of the entries' domain.
    DomainGE,
}

impl DetMethod {
    /// The method named as SymPy's `det` accepts it (`"bareis"` and
    /// `"det_lu"` are aliases).
    pub fn from_name(name: &str) -> Option<DetMethod> {
        Some(match name.to_lowercase().as_str() {
            "bareiss" | "bareis" => DetMethod::Bareiss,
            "berkowitz" => DetMethod::Berkowitz,
            "lu" | "det_lu" => DetMethod::LU,
            "bird" => DetMethod::Bird,
            "laplace" => DetMethod::Laplace,
            "domain-ge" => DetMethod::DomainGE,
            _ => return None,
        })
    }
}

/// The zero test a routine uses: SymPy's `_iszero` (`x.is_zero`) or
/// `_is_zero_after_expand_mul`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ZeroTest {
    IsZero,
    ExpandMul,
}
