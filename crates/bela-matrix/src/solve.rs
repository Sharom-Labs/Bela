//! Linear solves and the QR decomposition as SymPy computes them
//! (`sympy/matrices/solvers.py`, `decompositions.py`): `gauss_jordan_solve`
//! from the reduced row echelon form of `[A | B]`, Gram-Schmidt `QR` and
//! back substitution, and the Cholesky and LDL solves of the normal
//! equations when the matrix isn't Hermitian.
#[allow(unused_imports)]
use crate::prelude::*;

use super::{Conjugate, MResult, Matrix, MatrixError, Structure};
use crate::assume::{Fact, ask};
use crate::expr::{Expr, Node};

/// The result of `M.gauss_jordan_solve(B)`.
pub struct GaussJordan {
    pub solution: Matrix,
    pub params: Matrix,
    pub free_vars: Vec<usize>,
}

/// `M[:, :-k]` and `M[:, -k:]` as Python slices them (`-0` is `0`).
fn split_cols(m: &Matrix, k: usize) -> (Matrix, Matrix) {
    let at = if k == 0 { 0 } else { m.cols - k.min(m.cols) };
    (
        m.block(0, m.rows, 0, at),
        m.block(0, m.rows, if k == 0 { 0 } else { at }, m.cols),
    )
}

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub trait SolveContext {
    /// `M.gauss_jordan_solve(B)`.
    fn matrix_gauss_jordan_solve(&self, m: &Matrix, b: &Matrix) -> MResult<GaussJordan>;
    /// `M.solve(rhs)` by Gauss-Jordan elimination.
    fn matrix_solve_gj(&self, m: &Matrix, rhs: &Matrix) -> MResult<Matrix>;
    /// `M._QRdecomposition_optional(normalize)`: Gram-Schmidt over the
    /// columns, dropping the dependent ones.
    fn matrix_qr(&self, m: &Matrix, normalize: bool) -> MResult<(Matrix, Matrix)>;
    /// QR with the host's mutable work-container name for operator errors.
    /// The shared engine's standalone Matrix is dense by default.
    fn matrix_qr_named(
        &self,
        m: &Matrix,
        normalize: bool,
        mutable_class: &str,
    ) -> MResult<(Matrix, Matrix)>;
    /// Rank-one Moore-Penrose inverse without an arbitrary symbolic pivot.
    /// `None` leaves non-vectors to the general rank decomposition.
    fn matrix_pinv_vector(&self, m: &Matrix) -> MResult<Option<Matrix>>;
    /// `M.QRsolve(b)`.
    fn matrix_qr_solve(&self, m: &Matrix, b: &Matrix) -> MResult<Matrix>;
    /// `M.cholesky(hermitian)` with its checks.
    fn matrix_cholesky_checked(&self, m: &Matrix, hermitian: bool) -> MResult<Matrix>;
    /// `M.LDLdecomposition(hermitian)` with its checks.
    fn matrix_ldl_checked(&self, m: &Matrix, hermitian: bool) -> MResult<(Matrix, Matrix)>;
    /// `M.lower_triangular_solve(rhs)` with its checks.
    fn matrix_lower_solve(&self, m: &Matrix, rhs: &Matrix) -> MResult<Matrix>;
    /// `M.upper_triangular_solve(rhs)` with its checks.
    fn matrix_upper_solve(&self, m: &Matrix, rhs: &Matrix) -> MResult<Matrix>;
    /// `M.diagonal_solve(rhs)` with its checks.
    fn matrix_diagonal_solve_checked(&self, m: &Matrix, rhs: &Matrix) -> MResult<Matrix>;
    /// `M.cholesky_solve(rhs)`.
    fn matrix_cholesky_solve(&self, m: &Matrix, rhs: &Matrix) -> MResult<Matrix>;
    /// `M.LDLsolve(rhs)`.
    fn matrix_ldl_solve(&self, m: &Matrix, rhs: &Matrix) -> MResult<Matrix>;
    /// `M.cramer_solve(rhs, det_method)`: each unknown the determinant of
    /// `M` with a column replaced by the right-hand side, over `det(M)`.
    /// `det` is the determinant (`_det_bird`, `_det_laplace`, `M.det`).
    fn matrix_cramer_solve(
        &self,
        m: &Matrix,
        rhs: &Matrix,
        det: &mut dyn FnMut(&Matrix) -> MResult<Expr>,
    ) -> MResult<Matrix>;
}

impl SolveContext for crate::Context {
    fn matrix_gauss_jordan_solve(&self, m: &Matrix, b: &Matrix) -> MResult<GaussJordan> {
        let aug = m.row_join(b)?;
        let b_cols = b.cols;
        let col = split_cols(&aug, b_cols).0.cols;
        let (reduced, pivots) = self.matrix_rref_with(
            &aug,
            true,
            &mut super::NativeElimination {
                context: self,
                zero: super::ZeroTest::IsZero,
            },
        )?;
        let (a, v) = split_cols(&reduced, b_cols);
        let pivots: Vec<usize> = pivots.into_iter().filter(|p| *p < col).collect();
        let rank = pivots.len();
        let free: Vec<usize> = (0..a.cols).filter(|c| !pivots.contains(c)).collect();
        let permutation: Vec<usize> = pivots.iter().chain(&free).copied().collect();
        let rest = v.block(rank.min(v.rows), v.rows, 0, v.cols);
        if self.matrix_structure(&rest, Structure::ZeroMatrix) != Some(true) {
            return Err(MatrixError::Value("Linear system has no solution".into()));
        }
        let name = self.tau_name(&aug);
        let nparams = (col - rank) * b_cols;
        let taus: Vec<Expr> = (0..nparams)
            .map(|k| self.symbol(&format!("{name}{k}")))
            .collect();
        let tau = Matrix::new(col - rank, b_cols, taus);
        let vv = a.submatrix(&(0..rank).collect::<Vec<_>>(), &free);
        let vt = v.block(0, rank, 0, v.cols);
        let top = self.mat_minus(&vt, &self.mat_times(&vv, &tau)?);
        let free_sol = top.col_join(&tau)?;
        let mut sol = Matrix::zeros(self, col, b_cols);
        for (k, &p) in permutation.iter().enumerate().take(col) {
            let row = free_sol.block(k, k + 1, 0, free_sol.cols);
            sol.set_block(self, p, 0, &row);
        }
        Ok(GaussJordan {
            solution: sol,
            params: tau,
            free_vars: free,
        })
    }
    fn matrix_solve_gj(&self, m: &Matrix, rhs: &Matrix) -> MResult<Matrix> {
        let singular = || MatrixError::NonInvertible("Matrix det == 0; not invertible.".into());
        match self.matrix_gauss_jordan_solve(m, rhs) {
            Ok(r) if r.params.data.is_empty() => Ok(r.solution),
            Ok(_) => Err(singular()),
            Err(
                MatrixError::Value(_)
                | MatrixError::Shape(_)
                | MatrixError::NonInvertible(_)
                | MatrixError::NonSquare(_),
            ) => Err(singular()),
            Err(e) => Err(e),
        }
    }
    fn matrix_qr(&self, m: &Matrix, normalize: bool) -> MResult<(Matrix, Matrix)> {
        self.matrix_qr_named(m, normalize, "MutableDenseMatrix")
    }
    fn matrix_qr_named(
        &self,
        m: &Matrix,
        normalize: bool,
        mutable_class: &str,
    ) -> MResult<(Matrix, Matrix)> {
        if m.data
            .iter()
            .any(|e| ask(e, Fact::Commutative) == Some(false))
        {
            // SymPy recurses without end in its normalization here.
            return Err(MatrixError::NotImplemented(
                "QR decomposition of noncommutative entries".into(),
            ));
        }
        // Distributing the binary fraction of a sum (`z - 2.5`) as a Float can
        // round the numerator of a projection and the norm below it
        // differently, and then the quotient is wrong for a small `z - 2.5`.
        // So the sums keep these fractions exact.
        let witness_matrix = m;
        let lifted = self.with_exact_offsets(m)?;
        let m = lifted.as_ref().unwrap_or(m);
        let dot = |u: &Matrix, v: &Matrix| self.matrix_dot(u, v, Conjugate::Left);
        let zero = |x: &Matrix| self.matrix_structure(x, Structure::ZeroMatrix) == Some(true);
        let project = |use_minor: bool| -> MResult<(Matrix, Matrix)> {
            let mut q = m.clone();
            let mut r = Matrix::zeros(self, m.cols, m.cols);
            let mut ranked = vec![];
            let mut independent = vec![false; m.cols];
            for j in 0..m.cols {
                // A certified full basis spans every further finite scalar column.
                // Its residual is identically zero on the same defined generic
                // domain as the existing QR formulas. Do not expand that zero:
                // retaining it can dwarf the actual projection coefficients.
                let full_span = !ranked.is_empty()
                    && ranked.len() == m.rows
                    && ranked.iter().all(|&i| independent[i])
                    && ((0..m.rows).all(|i| {
                        let e = m.get(i, j);
                        ask(e, Fact::Finite) == Some(true)
                            && ask(e, Fact::Commutative) == Some(true)
                            && !e.has_accum()
                            && !e.needs_host()
                    }) || self.matrix_qr_column_defined_witness(m, j));
                let mut columns = ranked.clone();
                columns.push(j);
                independent[j] =
                    use_minor && self.matrix_qr_minor_witness(witness_matrix, &columns);
                for (i, &proven_independent) in independent.iter().enumerate().take(j) {
                    let qi = q.column(i);
                    if zero(&qi) {
                        continue;
                    }
                    // Preserve factors until the projection quotient is formed:
                    // expanding its denominator first prevents exact cancellation
                    // and inflates every subsequent column. A defined exact
                    // nonzero value can certify the norm before expansion. If
                    // that bounded certificate fails, keep the original expanded
                    // zero-norm proof (including its errors) unchanged.
                    let raw_norm = dot(&qi, &qi)?;
                    if !(proven_independent
                        || bela_core::ext::simplify_residual::exact_rational_nonzero_witness(
                            self, &raw_norm,
                        )
                        || bela_core::ext::simplify_residual::exact_interval_nonzero_witness(
                            self, &raw_norm,
                        ))
                    {
                        let norm = self.mat_dps(&raw_norm);
                        if self.vanishes_for_certain(&norm)? {
                            continue;
                        }
                    }
                    let column = if full_span { m.column(j) } else { q.column(j) };
                    // A one-coordinate projection is a linear quotient. Do
                    // not build and expand conj(p)*p for an inexact symbolic
                    // pivot: rounding the coefficients of that product can
                    // destroy cancellation near p=0 even when p is nonzero.
                    let mut support = (0..qi.rows).filter(|&row| !qi.get(row, 0).is_zero());
                    let pivot = support.next().filter(|_| support.next().is_none());
                    let rij = if full_span
                        && let Some(row) = pivot
                        && crate::traverse::post_order(std::slice::from_ref(qi.get(row, 0)))
                            .iter()
                            .any(|e| {
                                matches!(e.node(), Node::Number(crate::number::Number::Float(_)))
                            }) {
                        self.op_div(column.get(row, 0), qi.get(row, 0))
                    } else {
                        self.op_div(&dot(&qi, &column)?, &raw_norm)
                    };
                    r.setitem(self, i, j, rij);
                    let rij = self.mat_dps(r.get(i, j));
                    r.setitem(self, i, j, rij);
                    if !full_span {
                        let step = self.matrix_scalar_mul(&qi, r.get(i, j), false);
                        let qj = self.mat_minus(&q.column(j), &step);
                        q.set_block(self, 0, j, &qj);
                    }
                }
                if full_span {
                    q.set_block(self, 0, j, &Matrix::zeros(self, m.rows, 1));
                    continue;
                }
                let qj = self.mat_dps_all(&q.column(j));
                q.set_block(self, 0, j, &qj);
                let raw_norm = dot(&qj, &qj)?;
                let norm = (!(independent[j]
                    || bela_core::ext::simplify_residual::exact_rational_nonzero_witness(
                        self, &raw_norm,
                    )
                    || bela_core::ext::simplify_residual::exact_interval_nonzero_witness(
                        self, &raw_norm,
                    )))
                .then(|| self.mat_dps(&raw_norm));
                if !zero(&qj)
                    && match norm {
                        None => true, // Exact, assumption-valid nonzero certificate.
                        Some(ref norm) => !self.vanishes_for_certain(norm)?,
                    }
                {
                    ranked.push(j);
                    r.setitem(self, j, j, self.one());
                }
            }
            let all_rows: Vec<usize> = (0..q.rows).collect();
            let all_cols: Vec<usize> = (0..r.cols).collect();
            let q = q.submatrix(&all_rows, &ranked);
            let r = r.submatrix(&ranked, &all_cols);
            Ok((q, r))
        };
        let (mut q, mut r) = project(m.cols <= 3)?;
        // Keep the original arithmetic order for valid wide decompositions.
        // Retry only after a dimension contradiction; the witness then
        // lets the full-span path discard a rounded zero residual.
        if m.cols > 3 && (2..=3).contains(&m.rows) && q.cols > m.rows {
            (q, r) = project(true)?;
        }
        if normalize {
            for i in 0..q.cols {
                let norm = self.matrix_norm(&q.column(i), None)?;
                let qi = self.mat_over_named(&q.column(i), &norm, mutable_class, "/=")?;
                q.set_block(self, 0, i, &qi);
                let ri = self.matrix_scalar_mul(&r.block(i, i + 1, 0, r.cols), &norm, false);
                r.set_block(self, i, 0, &ri);
            }
        }
        Ok((q, r))
    }
    fn matrix_pinv_vector(&self, m: &Matrix) -> MResult<Option<Matrix>> {
        if (m.rows != 1 && m.cols != 1)
            || m.data.iter().any(|entry| !crate::assume::commutes(entry))
        {
            // The scalar Hermitian norm formula assumes a commutative
            // coefficient field. Preserve the legacy decomposition for NC
            // entries rather than moving an inverse through their adjoints.
            return Ok(None);
        }
        let h = self.matrix_conjugate(&m.transpose());
        if self.matrix_structure(m, Structure::ZeroMatrix) == Some(true) {
            return Ok(Some(h));
        }
        let norm = self.matrix_dot(m, m, Conjugate::Left)?;
        if self.vanishes_for_certain(&norm)? {
            return Ok(Some(Matrix::zeros(self, m.cols, m.rows)));
        }
        Ok(Some(self.mat_over(&h, &norm)?))
    }
    fn matrix_qr_solve(&self, m: &Matrix, b: &Matrix) -> MResult<Matrix> {
        let (q, r) = self.matrix_qr(m, true)?;
        if r.rows < r.cols {
            return Err(MatrixError::NonInvertible(
                "The columns of the matrix are not linearly independent.".into(),
            ));
        }
        let y = self.mat_times(&self.mat_h(&q)?, b)?;
        let n = r.rows;
        let mut x: Vec<Matrix> = vec![];
        for j in (0..n).rev() {
            let mut tmp = y.block(j, j + 1, 0, y.cols);
            for k in j + 1..n {
                let step = self.matrix_scalar_mul(&x[n - 1 - k], r.get(j, k), true);
                tmp = self.mat_minus(&tmp, &step);
            }
            let tmp = self.mat_dps_all(&tmp);
            x.push(self.mat_over(&tmp, r.get(j, j))?);
        }
        let mut it = x.into_iter().rev();
        match it.next() {
            None => Ok(Matrix {
                rows: 0,
                cols: 0,
                data: vec![],
            }),
            Some(first) => it.try_fold(first, |acc, v| acc.col_join(&v)),
        }
    }
    fn matrix_cholesky_checked(&self, m: &Matrix, hermitian: bool) -> MResult<Matrix> {
        self.check_hermitian_or_symmetric(m, hermitian)?;
        self.matrix_cholesky(m, hermitian)
    }
    fn matrix_ldl_checked(&self, m: &Matrix, hermitian: bool) -> MResult<(Matrix, Matrix)> {
        self.check_hermitian_or_symmetric(m, hermitian)?;
        self.matrix_ldl(m, hermitian)
    }
    fn matrix_lower_solve(&self, m: &Matrix, rhs: &Matrix) -> MResult<Matrix> {
        if !m.is_square() {
            return Err(MatrixError::NonSquare("Matrix must be square.".into()));
        }
        if rhs.rows != m.rows {
            return Err(MatrixError::Shape("Matrices size mismatch.".into()));
        }
        if self.matrix_structure(m, Structure::Lower) != Some(true) {
            return Err(MatrixError::Value(
                "Matrix must be lower triangular.".into(),
            ));
        }
        self.matrix_triangular_solve(m, rhs, false)
    }
    fn matrix_upper_solve(&self, m: &Matrix, rhs: &Matrix) -> MResult<Matrix> {
        if !m.is_square() {
            return Err(MatrixError::NonSquare("Matrix must be square.".into()));
        }
        if rhs.rows != m.rows {
            return Err(MatrixError::Shape("Matrix size mismatch.".into()));
        }
        if self.matrix_structure(m, Structure::Upper) != Some(true) {
            return Err(MatrixError::Type("Matrix is not upper triangular.".into()));
        }
        self.matrix_triangular_solve(m, rhs, true)
    }
    fn matrix_diagonal_solve_checked(&self, m: &Matrix, rhs: &Matrix) -> MResult<Matrix> {
        if self.matrix_structure(m, Structure::Diagonal) != Some(true) {
            return Err(MatrixError::Type("Matrix should be diagonal".into()));
        }
        // Rows or columns of zeros beyond a square leave no unique solution.
        if rhs.rows != m.rows || m.rows != m.cols {
            return Err(MatrixError::Type("Size mismatch".into()));
        }
        for i in 0..m.rows {
            if self.vanishes_for_certain(m.get(i, i))? {
                return Err(MatrixError::NonInvertible(
                    "Matrix det == 0; not invertible.".into(),
                ));
            }
        }
        Ok(self.matrix_diagonal_solve(m, rhs))
    }
    fn matrix_cholesky_solve(&self, m: &Matrix, rhs: &Matrix) -> MResult<Matrix> {
        let (m, rhs, hermitian) = self.hermitian_reform(m, rhs)?;
        let l = self.matrix_cholesky_checked(&m, hermitian)?;
        let y = self.matrix_lower_solve(&l, &rhs)?;
        let lt = if hermitian {
            self.mat_h(&l)?
        } else {
            self.mat_t(&l)
        };
        self.matrix_upper_solve(&lt, &y)
    }
    fn matrix_ldl_solve(&self, m: &Matrix, rhs: &Matrix) -> MResult<Matrix> {
        let (m, rhs, hermitian) = self.hermitian_reform(m, rhs)?;
        let (l, d) = self.matrix_ldl_checked(&m, hermitian)?;
        let y = self.matrix_lower_solve(&l, &rhs)?;
        let z = self.matrix_diagonal_solve_checked(&d, &y)?;
        let lt = if hermitian {
            self.mat_h(&l)?
        } else {
            self.mat_t(&l)
        };
        self.matrix_upper_solve(&lt, &z)
    }
    fn matrix_cramer_solve(
        &self,
        m: &Matrix,
        rhs: &Matrix,
        det: &mut dyn FnMut(&Matrix) -> MResult<Expr>,
    ) -> MResult<Matrix> {
        let det_m = det(m)?;
        if self.vanishes_for_certain(&det_m)? {
            return Err(MatrixError::NonInvertible(
                "Matrix det == 0; not invertible.".into(),
            ));
        }
        let mut x = Matrix::zeros(self, rhs.rows, rhs.cols);
        for sol in 0..rhs.cols {
            for col in 0..rhs.rows {
                let mut a = m.clone();
                for i in 0..m.rows {
                    if col < m.cols {
                        a.set(i, col, rhs.get(i, sol).clone());
                    }
                }
                let v = self.op_div(&det(&a)?, &det_m);
                x.setitem(self, col, sol, v);
            }
        }
        Ok(x)
    }
}

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub(crate) trait SolveContextInternal {
    /// `uniquely_named_symbol('tau', [aug], compare=lambda i:
    /// str(i).rstrip('1234567890'), modify=lambda s: '_' + s).name`.
    fn tau_name(&self, aug: &Matrix) -> String;
    /// `M._hermitian_reform(rhs)`: the system as one with a Hermitian (or
    /// symmetric) matrix, and which of the two it is.
    fn hermitian_reform(&self, m: &Matrix, rhs: &Matrix) -> MResult<(Matrix, Matrix, bool)>;
    fn check_hermitian_or_symmetric(&self, m: &Matrix, hermitian: bool) -> MResult<()>;
    /// `m` with rational numbers for the Floats that are terms of sums with
    /// symbols, if these are small binary fractions; `None` without any.
    fn with_exact_offsets(&self, m: &Matrix) -> MResult<Option<Matrix>>;
}

impl SolveContextInternal for crate::Context {
    fn with_exact_offsets(&self, m: &Matrix) -> MResult<Option<Matrix>> {
        let mut out: Option<Matrix> = None;
        for (at, e) in m.data.iter().enumerate() {
            let Node::Add(terms) = e.node() else {
                continue;
            };
            if self.free_symbols(e).is_empty() {
                continue;
            }
            let exact = |t: &Expr| -> Option<Expr> {
                let Node::Number(crate::number::Number::Float(f)) = t.node() else {
                    return None;
                };
                let size = f.value().abs();
                if !(1e-4..1e6).contains(&size) {
                    return None;
                }
                let value = f.to_big_rational()?;
                (value.denom().bits() <= 16 && value.numer().bits() <= 32)
                    .then(|| self.number(crate::number::Number::from_big_rational(value)))
            };
            // Another Float in the entry would round the sum again.
            let floats = crate::traverse::post_order(std::slice::from_ref(e))
                .iter()
                .filter(|t| matches!(t.node(), Node::Number(crate::number::Number::Float(_))))
                .count();
            let Some(offset) = terms.iter().find_map(|t| Some((t, exact(t)?))) else {
                continue;
            };
            if floats != 1 {
                continue;
            }
            let terms = terms
                .iter()
                .map(|t| {
                    if t == offset.0 {
                        offset.1.clone()
                    } else {
                        t.clone()
                    }
                })
                .collect();
            out.get_or_insert_with(|| m.clone()).data[at] = self.add_(terms);
        }
        Ok(out)
    }
    fn tau_name(&self, aug: &Matrix) -> String {
        let mut names: Vec<String> = vec![];
        for e in &aug.data {
            for s in self.free_symbols(e) {
                if let Node::Symbol(sym) = s.node() {
                    names.push(
                        sym.name()
                            .trim_end_matches(|c: char| c.is_ascii_digit())
                            .to_string(),
                    );
                }
            }
        }
        let mut x = "tau".to_string();
        while names.contains(&x) {
            x = format!("_{x}");
        }
        x
    }
    fn hermitian_reform(&self, m: &Matrix, rhs: &Matrix) -> MResult<(Matrix, Matrix, bool)> {
        if m.rows < m.cols {
            return Err(MatrixError::NotImplemented(
                "Under-determined System. Try M.gauss_jordan_solve(rhs)".into(),
            ));
        }
        let mut hermitian = true;
        let mut reform = false;
        if self.matrix_structure(m, Structure::Symmetric { simplify: true }) == Some(true) {
            hermitian = false;
        } else if self.matrix_structure(m, Structure::Hermitian) != Some(true) {
            reform = true;
        }
        if reform || self.fuzzy_positive_definite(m) == Some(false) {
            let h = self.mat_h(m)?;
            let mm = self.mat_times(&h, m)?;
            let rhs = self.mat_times(&h, rhs)?;
            let hermitian =
                self.matrix_structure(&mm, Structure::Symmetric { simplify: true }) != Some(true);
            return Ok((mm, rhs, hermitian));
        }
        Ok((m.clone(), rhs.clone(), hermitian))
    }
    fn check_hermitian_or_symmetric(&self, m: &Matrix, hermitian: bool) -> MResult<()> {
        if !m.is_square() {
            return Err(MatrixError::NonSquare("Matrix must be square.".into()));
        }
        if hermitian && self.matrix_structure(m, Structure::Hermitian) != Some(true) {
            return Err(MatrixError::Value("Matrix must be Hermitian.".into()));
        }
        if !hermitian
            && self.matrix_structure(m, Structure::Symmetric { simplify: true }) != Some(true)
        {
            return Err(MatrixError::Value("Matrix must be symmetric.".into()));
        }
        Ok(())
    }
}
