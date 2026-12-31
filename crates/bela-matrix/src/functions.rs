//! Matrix functions through the Jordan form, as SymPy's `MatrixBase`
//! computes them (`sympy/matrices/matrixbase.py`): `pow` (with
//! `_matrix_pow_by_jordan_blocks`), `exp` and `log`.
#[allow(unused_imports)]
use crate::prelude::*;

use super::{MResult, Matrix, MatrixError, PowMethod, Structure, stored};
use crate::assume::{Fact, ask};
use crate::expr::{Expr, Func, Node};
use crate::number::Number;

/// The result of `M.pow(exp)`: a matrix, or the unevaluated `MatPow(M, exp)`.
pub enum MatrixPow {
    Matrix(Matrix),
    Unevaluated(Expr),
}

/// `exp.is_Number and exp % 1 == 0`: the integer value of an integral
/// number. An error for one too large to store.
fn integral(e: &Expr) -> Result<Option<crate::Integer>, MatrixError> {
    Ok(match e.as_number() {
        Some(Number::Integer(i)) => Some(i.clone()),
        Some(n @ Number::Float(f)) if f.is_integer_valued() => Some(n.truncated()?),
        _ => None,
    })
}

fn is_matrix_error(e: &MatrixError) -> bool {
    matches!(
        e,
        MatrixError::Matrix(_)
            | MatrixError::NonSquare(_)
            | MatrixError::Shape(_)
            | MatrixError::NonInvertible(_)
            | MatrixError::NonPositiveDefinite(_)
    )
}

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub trait FunctionsContext {
    /// `M.get_diag_blocks()`.
    fn matrix_diag_blocks(&self, m: &Matrix) -> Vec<Matrix>;
    /// `M.pow(exp, method)`.
    fn matrix_pow_expr(&self, m: &Matrix, exp: &Expr, method: Option<&str>) -> MResult<MatrixPow>;
    /// `_matrix_pow_by_jordan_blocks(num)`.
    fn matrix_pow_jordan(&self, m: &Matrix, n: &Expr) -> MResult<Matrix>;
    /// `M.exp()`.
    fn matrix_exp(&self, m: &Matrix) -> MResult<Matrix>;
    /// `M.log(simplify)` (with `simplify=cancel`, which leaves matrices alone).
    fn matrix_log(&self, m: &Matrix, simplify: bool) -> MResult<Matrix>;
}

impl FunctionsContext for crate::Context {
    fn matrix_diag_blocks(&self, m: &Matrix) -> Vec<Matrix> {
        // `recurse_sub_blocks` with Python's clipped slices, so a
        // non-square matrix (or remainder) is split as SymPy splits it.
        let mut out = vec![];
        let (mut r0, mut c0) = (0, 0);
        loop {
            let (rows, cols) = (m.rows - r0, m.cols - c0);
            if cols == 0 {
                // Rows without columns: SymPy's `M[i:, 0]` fails (the
                // caller reports it); nothing left for a square matrix.
                break;
            }
            let any = |rs: std::ops::Range<usize>, cs: std::ops::Range<usize>| {
                rs.clone()
                    .any(|r| cs.clone().any(|c| stored(m.get(r0 + r, c0 + c))))
            };
            let Some(i) = (1..=rows).find(|&i| {
                let right = any(0..i.min(rows), i.min(cols)..cols);
                let below = any(i..rows, 0..i.min(cols));
                !(right || below)
            }) else {
                break;
            };
            let w = i.min(cols);
            let ridx: Vec<usize> = (r0..r0 + i).collect();
            let cidx: Vec<usize> = (c0..c0 + w).collect();
            out.push(m.submatrix(&ridx, &cidx));
            if (i, w) == (rows, cols) {
                break;
            }
            r0 += i;
            c0 += w;
        }
        out
    }
    fn matrix_pow_expr(&self, m: &Matrix, exp: &Expr, method: Option<&str>) -> MResult<MatrixPow> {
        use MatrixPow::Matrix as M;
        if !matches!(
            method,
            None | Some("multiply" | "mulsimp" | "jordan" | "cayley")
        ) {
            return Err(MatrixError::Type("No such method".into()));
        }
        if !m.is_square() {
            return Err(MatrixError::NonSquare(String::new()));
        }
        if ask(exp, Fact::Zero) == Some(true) {
            return Ok(M(Matrix::eye(self, m.rows)));
        }
        if exp.is_one() {
            return Ok(M(m.clone()));
        }
        if self.matrix_structure(m, Structure::Diagonal) == Some(true) {
            let mut out = Matrix::zeros(self, m.rows, m.cols);
            for i in 0..m.rows {
                out.set(i, i, self.pow_(m.get(i, i), exp));
            }
            return Ok(M(out));
        }
        let mut a = m.clone();
        let mut exp = exp.clone();
        let int = integral(&exp)?;
        if let Some(n) = &int {
            if a.rows == 1 {
                return Ok(M(Matrix::new(1, 1, vec![self.pow_(&a.data[0], &exp)])));
            }
            if n.is_negative() {
                exp = self.neg_(&exp);
                a = self.matrix_inv(&a)?;
            }
        }
        let int = int.map(|n| n.abs());
        let need_int = |name: &str| {
            MatrixError::Value(format!("{name} method is only valid for integer powers"))
        };
        match method {
            Some("jordan") => return Ok(M(self.matrix_pow_jordan(&a, &exp)?)),
            Some("cayley") => {
                let n = int.ok_or_else(|| need_int("cayley"))?;
                return Ok(M(self.matrix_pow_cayley(&a, &n)?));
            }
            Some(name @ ("mulsimp" | "multiply")) => {
                let n = int.ok_or_else(|| need_int(name))?;
                let how = if name == "mulsimp" {
                    PowMethod::MulSimp
                } else {
                    PowMethod::Multiply
                };
                return Ok(M(self.matrix_pow(&a, &n, how)?));
            }
            _ => {}
        }
        if let Some(n) = int {
            return Ok(M(self.matrix_pow(&a, &n, PowMethod::Auto)?));
        }
        match self.matrix_pow_jordan(&a, &exp) {
            Ok(r) => Ok(M(r)),
            Err(MatrixError::NonInvertible(msg)) => {
                if ask(&exp, Fact::Integer) == Some(false)
                    || ask(&exp, Fact::Nonnegative) == Some(false)
                {
                    return Err(MatrixError::NonInvertible(msg));
                }
                let base = crate::matrix_node::from_matrix(self, &a);
                let e = crate::ext::operations::of(&base)
                    .and_then(|f| f.power_node(self, &base, &exp))
                    .unwrap_or_else(|| {
                        Err(crate::Error::Unsupported(
                            "symbolic matrix power requires matrix expressions".into(),
                        ))
                    })?;
                Ok(MatrixPow::Unevaluated(e))
            }
            Err(e) => Err(e),
        }
    }
    fn matrix_pow_jordan(&self, m: &Matrix, n: &Expr) -> MResult<Matrix> {
        let (p, j) = self.matrix_jordan_form(m, true)?;
        let p = p.expect("calc_transform");
        let mut cells = vec![];
        for cell in self.matrix_diag_blocks(&j) {
            cells.push(self.jordan_cell_power(&cell, n)?);
        }
        let pj = self.matrix_multiply(&p, &self.block_diag(&cells), None);
        Ok(self.matrix_multiply(&pj, &self.matrix_inv(&p)?, None))
    }
    fn matrix_exp(&self, m: &Matrix) -> MResult<Matrix> {
        crate::install();
        if !m.is_square() {
            return Err(MatrixError::NonSquare(
                "Exponentiation is valid only for square matrices".into(),
            ));
        }
        let (p, j) = self.matrix_jordan_form(m, true).map_err(|e| {
            if is_matrix_error(&e) {
                MatrixError::NotImplemented(
                    "Exponentiation is implemented only for matrices for which the Jordan normal form can be computed"
                        .into(),
                )
            } else {
                e
            }
        })?;
        let p = p.expect("calc_transform");
        let mut blocks = vec![];
        for cell in self.matrix_diag_blocks(&j) {
            blocks.push(self.matrix_exp_jblock(&cell)?);
        }
        let ej = self.block_diag(&blocks);
        let pe = self.matrix_multiply(&p, &ej, None);
        let mut ret = self.matrix_multiply(&pe, &self.matrix_inv(&p)?, None);
        if m.data
            .iter()
            .filter(|e| stored(e))
            .all(|e| ask(e, Fact::Real) == Some(true))
        {
            for x in &mut ret.data {
                *x = self.func(Func::Re, std::slice::from_ref(x))?;
            }
        }
        Ok(ret)
    }
    fn matrix_log(&self, m: &Matrix, simplify: bool) -> MResult<Matrix> {
        if !m.is_square() {
            return Err(MatrixError::NonSquare(
                "Logarithm is valid only for square matrices".into(),
            ));
        }
        // `simplify=cancel` (the default) cancels each entry of `self`, of
        // `P.inv()` and of the result; a falsy `simplify` none.
        let cancel = |x: &Matrix| -> MResult<Matrix> {
            let data = x
                .data
                .iter()
                .map(|e| self.cancel(e, &[]))
                .collect::<crate::Result<Vec<_>>>()?;
            Ok(Matrix::new(x.rows, x.cols, data))
        };
        let m = &if simplify { cancel(m)? } else { m.clone() };
        let (p, j) = self.matrix_jordan_form(m, true).map_err(|e| {
            if is_matrix_error(&e) {
                MatrixError::NotImplemented(
                    "Logarithm is implemented only for matrices for which the Jordan normal form can be computed"
                        .into(),
                )
            } else {
                e
            }
        })?;
        let p = p.expect("calc_transform");
        let mut blocks = vec![];
        for cell in self.matrix_diag_blocks(&j) {
            blocks.push(self.matrix_log_jblock(&cell)?);
        }
        let ej = self.block_diag(&blocks);
        let pe = self.matrix_multiply(&p, &ej, None);
        let pinv = self.matrix_inv(&p)?;
        if !simplify {
            return Ok(self.matrix_multiply(&pe, &pinv, None));
        }
        cancel(&self.matrix_multiply(&pe, &cancel(&pinv)?, None))
    }
}

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub(crate) trait FunctionsContextInternal {
    /// `jordan_cell_power(jc, n)`.
    fn jordan_cell_power(&self, jc: &Matrix, n: &Expr) -> MResult<Matrix>;
}

impl FunctionsContextInternal for crate::Context {
    fn jordan_cell_power(&self, jc: &Matrix, n: &Expr) -> MResult<Matrix> {
        let size = jc.rows;
        let l = jc.get(0, 0).clone();
        let mut out = jc.clone();
        let nonneg = ask(n, Fact::Nonnegative) == Some(true);
        if ask(&l, Fact::Zero) == Some(true) {
            if size == 1 && nonneg {
                out.set(0, 0, self.pow_(&l, n));
            } else if !(ask(n, Fact::Integer) == Some(true) && nonneg) {
                return Err(MatrixError::NonInvertible(
                    "Non-invertible matrix can only be raised to a nonnegative integer".into(),
                ));
            } else {
                for i in 0..size {
                    out.set(
                        0,
                        i,
                        self.func(Func::KroneckerDelta, &[self.int(i as i64), n.clone()])?,
                    );
                }
            }
        } else {
            for i in 0..size {
                let k = self.int(i as i64);
                let mut bn = self.func(Func::Binomial, &[n.clone(), k.clone()])?;
                if let Node::Func(Func::Binomial, a) = bn.node() {
                    if let Some(x) = bela_core::ext::special_functions::get()
                        .and_then(|methods| methods.expand_func(self, &bn, Func::Binomial, a))
                    {
                        bn = x;
                    }
                }
                let lp = self.pow_(&l, &self.sub_(n, &k));
                out.set(0, i, self.mul_(vec![lp, bn]));
            }
        }
        for i in 0..size {
            for j in 1..size - i {
                let v = out.get(j - 1, i + j - 1).clone();
                out.set(j, i + j, v);
            }
        }
        Ok(out)
    }
}
