//! Matrix functions and quantities built on the eigenvalues: the
//! exponential and logarithm of a Jordan block, `analytic_func`, powers by
//! Cayley-Hamilton, `singular_values`, the matrix norms and
//! `condition_number` (`sympy/matrices/matrixbase.py`).
//!
//! Ported from SymPy 1.14, Copyright (c) SymPy Development Team,
//! BSD-3-Clause.
#[allow(unused_imports)]
use crate::prelude::*;

use super::{Eigenvals, MResult, Matrix, MatrixError, stored};
use crate::assume::{Fact, ask, is_number};
use crate::expr::{Context, Expr, Func, Special};
use crate::number::Number;
use bela_polytools::roots::RootsOpts;

/// `banded(size, {k: bands[k]})` of the upper bands.
pub(super) fn banded(c: &Context, size: usize, bands: &[Expr]) -> Matrix {
    let mut m = Matrix::zeros(c, size, size);
    for (k, v) in bands.iter().enumerate() {
        for i in 0..size.saturating_sub(k) {
            m.set(i, i + k, v.clone());
        }
    }
    m
}

/// Which order of `M.norm(ord)`.
fn is_int(e: Option<&Expr>, k: i64) -> bool {
    e.is_some_and(|o| o.as_number().is_some_and(|n| *n == Number::int(k)))
}

fn is_special(e: Option<&Expr>, s: Special) -> bool {
    e.is_some_and(|o| matches!(o.node(), crate::Node::Special(x) if *x == s))
}

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub trait AnalyticContext {
    /// `M._eval_matrix_exp_jblock()`: `exp(l)/i!` on the `i`-th upper band.
    fn matrix_exp_jblock(&self, cell: &Matrix) -> MResult<Matrix>;
    /// `M._eval_matrix_log_jblock()`: `log(l)`, then `-(-l)**-i/i` on the
    /// `i`-th upper band.
    fn matrix_log_jblock(&self, cell: &Matrix) -> MResult<Matrix>;
    /// `M._eval_pow_by_cayley(n)`: `M**n` as the combination of `I, M,
    /// M**2, ...` that the characteristic polynomial's recurrence gives.
    fn matrix_pow_cayley(&self, m: &Matrix, n: &crate::Integer) -> MResult<Matrix>;
    /// `M.analytic_func(f, x)`: `f(M)` as the polynomial in `M` that
    /// agrees with `f` (and its derivatives, for repeated eigenvalues) at
    /// the eigenvalues.
    fn matrix_analytic_func(&self, m: &Matrix, f: &Expr, x: &Expr) -> MResult<Matrix>;
    /// `M.singular_values()`: the square roots of the eigenvalues of
    /// `M.H*M` (or `M*M.H`), with multiplicity, padded with zeros to the
    /// number of columns, largest first by `default_sort_key`.
    fn matrix_singular_values(&self, m: &Matrix) -> MResult<Vec<Expr>>;
    /// The singular values without the zeros that `matrix_singular_values`
    /// adds for a wide matrix, one for each column.
    fn proper_singular_values(&self, m: &Matrix) -> MResult<Vec<Expr>>;
    /// `M.condition_number()`: the largest singular value over the
    /// smallest.
    fn matrix_condition_number(&self, m: &Matrix) -> MResult<Expr>;
    /// `M.norm(ord)`: of a vector, the 2-norm (`None`), 1-norm, max/min
    /// norms (`oo`, `-oo`) or the `ord`-th power sum; of a matrix, the
    /// maximum column sum (1), spectral norms (2, -2), maximum row sum
    /// (`oo`) or the Frobenius norm (`None`).
    fn matrix_norm(&self, m: &Matrix, ord: Option<&Expr>) -> MResult<Expr>;
}

impl AnalyticContext for crate::Context {
    fn matrix_exp_jblock(&self, cell: &Matrix) -> MResult<Matrix> {
        let exp_l = self.func(Func::Exp, std::slice::from_ref(cell.get(0, 0)))?;
        let mut fact = crate::Integer::from(1);
        let mut bands = vec![];
        for i in 0..cell.rows {
            if i > 0 {
                fact = fact.mul(&crate::Integer::from(i as i64));
            }
            bands.push(self.div_(&exp_l, &self.integer(fact.clone())));
        }
        Ok(banded(self, cell.rows, &bands))
    }
    fn matrix_log_jblock(&self, cell: &Matrix) -> MResult<Matrix> {
        let l = cell.get(0, 0).clone();
        if ask(&l, Fact::Zero) == Some(true) {
            return Err(MatrixError::Matrix(format!(
                "Could not take logarithm or reciprocal for the given eigenvalue {}",
                crate::display::to_str(&l)
            )));
        }
        let mut bands = vec![self.func(Func::Log, std::slice::from_ref(&l))?];
        let nl = self.neg_(&l);
        for i in 1..cell.rows {
            let i = i as i64;
            let t = self.pow_(&nl, &self.int(-i));
            bands.push(self.div_(&self.neg_(&t), &self.int(i)));
        }
        Ok(banded(self, cell.rows, &bands))
    }
    fn matrix_pow_cayley(&self, m: &Matrix, n: &crate::Integer) -> MResult<Matrix> {
        let n = n
            .to_i64()
            .and_then(|v| usize::try_from(v).ok())
            .ok_or_else(|| MatrixError::NotImplemented("a huge matrix power".into()))?;
        let row = m.rows;
        let (cp, _) = self.matrix_charpoly(m)?;
        let coeffs: Vec<Expr> = cp[1..].iter().map(|c| self.neg_(c)).collect();
        let coeffs = self.linrec_coeffs(&coeffs, n);
        let mut new_mat = Matrix::eye(self, row);
        let mut ans = Matrix::zeros(self, row, row);
        for c in coeffs.iter().take(row) {
            ans = self.matrix_add(&ans, &self.matrix_scalar_mul(&new_mat, c, true));
            new_mat = self.matrix_multiply(&new_mat, m, None);
        }
        Ok(ans)
    }
    fn matrix_analytic_func(&self, m: &Matrix, f: &Expr, x: &Expr) -> MResult<Matrix> {
        let eigen = match self.matrix_eigenvals(m, false, true, false, RootsOpts::default())? {
            Eigenvals::Dict(d) => d,
            Eigenvals::List(_) => unreachable!("multiple=False"),
        };
        let max_mul = eigen.iter().map(|(_, k)| *k).max().unwrap_or(0);
        let mut derivative = vec![f.clone()];
        for i in 0..max_mul.saturating_sub(1) {
            let d = self.diff1(&derivative[i], x)?;
            derivative.push(d);
        }
        let not_analytic = |v: &Expr| -> MResult<()> {
            if is_number(v) && ask(v, Fact::Complex) != Some(true) {
                return Err(MatrixError::Value(format!(
                    "Cannot evaluate the function because the function {} is not analytic at the given eigenvalue {}",
                    crate::display::to_str(f),
                    crate::display::to_str(v)
                )));
            }
            Ok(())
        };
        let n = m.rows;
        let mut r = Matrix::zeros(self, n, n);
        let mut f_val = Matrix::zeros(self, n, 1);
        let mut row = 0;
        for (i, mul) in &eigen {
            let mut mul = *mul;
            let v = self.subs(f, x, i)?;
            not_analytic(&v)?;
            f_val.set(row, 0, v);
            let mut val = self.one();
            for a in 0..n {
                r.set(row, a, val.clone());
                val = self.mul_(vec![val, i.clone()]);
            }
            if mul > 1 {
                let mut coe = vec![1i64; n];
                let mut deri = 1;
                while mul > 1 {
                    row += 1;
                    mul -= 1;
                    let d_i = self.subs(&derivative[deri], x, i)?;
                    not_analytic(&d_i)?;
                    f_val.set(row, 0, d_i);
                    for (a, ca) in coe.iter_mut().enumerate() {
                        let e = a as i64 - deri as i64;
                        if e < 0 {
                            r.set(row, a, self.zero());
                            *ca = 0;
                            continue;
                        }
                        *ca *= e + 1;
                        let p = self.pow_(i, &self.int(e));
                        r.set(row, a, self.mul_(vec![self.int(*ca), p]));
                    }
                    deri += 1;
                }
            }
            row += 1;
        }
        let c = self.matrix_solve_gj(&r, &f_val)?;
        let mut ans = Matrix::zeros(self, n, n);
        let mut pre = Matrix::eye(self, n);
        for i in 0..n {
            ans = self.matrix_add(&ans, &self.matrix_scalar_mul(&pre, &c.data[i], true));
            pre = self.matrix_multiply(&pre, m, None);
        }
        Ok(ans)
    }
    fn matrix_singular_values(&self, m: &Matrix) -> MResult<Vec<Expr>> {
        let h = self.mat_h(m)?;
        let p = if m.rows >= m.cols {
            self.matrix_multiply(&h, m, None)
        } else {
            self.matrix_multiply(m, &h, None)
        };
        let pairs = match self.matrix_eigenvals(&p, false, true, false, RootsOpts::default())? {
            Eigenvals::Dict(d) => d,
            Eigenvals::List(_) => unreachable!("multiple=False"),
        };
        let half = self.rat(1.into(), 2.into());
        let mut vals = vec![];
        for (k, v) in pairs {
            let s = self.pow_(&k, &half);
            vals.extend(std::iter::repeat_n(s, v));
        }
        while vals.len() < m.cols {
            vals.push(self.zero());
        }
        vals.sort_by_cached_key(crate::order::sort_key);
        vals.reverse();
        Ok(vals)
    }
    fn proper_singular_values(&self, m: &Matrix) -> MResult<Vec<Expr>> {
        let mut added = m.cols.saturating_sub(m.rows);
        let mut values = self.matrix_singular_values(m)?;
        values.retain(|value| {
            let keep = added == 0 || !value.is_zero();
            added -= usize::from(!keep);
            keep
        });
        Ok(values)
    }
    fn matrix_condition_number(&self, m: &Matrix) -> MResult<Expr> {
        if m.data.is_empty() {
            return Ok(self.zero());
        }
        let sv = self.proper_singular_values(m)?;
        let hi = self.func(Func::Max, &sv)?;
        let lo = self.func(Func::Min, &sv)?;
        Ok(self.div_(&hi, &lo))
    }
    fn matrix_norm(&self, m: &Matrix, ord: Option<&Expr>) -> MResult<Expr> {
        let mut vals: Vec<Expr> = m.data.iter().filter(|v| stored(v)).cloned().collect();
        if vals.is_empty() {
            vals.push(self.zero());
        }
        let abs = |e: &Expr| self.func_(Func::Abs, vec![e.clone()]);
        if m.rows == 1 || m.cols == 1 {
            if ord.is_none() || is_int(ord, 2) {
                let s = self.add_(
                    vals.iter()
                        .map(|v| self.pow_(&abs(v), &self.int(2)))
                        .collect(),
                );
                return Ok(self.pow_(&s, &self.rat(1.into(), 2.into())));
            }
            if is_int(ord, 1) {
                return Ok(self.add_(vals.iter().map(abs).collect()));
            }
            if is_special(ord, Special::Infinity) {
                return Ok(self.func(Func::Max, &vals.iter().map(abs).collect::<Vec<_>>())?);
            }
            if is_special(ord, Special::NegativeInfinity) {
                return Ok(self.func(Func::Min, &vals.iter().map(abs).collect::<Vec<_>>())?);
            }
            let o = ord.expect("an order");
            let s = self.add_(vals.iter().map(|v| self.pow_(&abs(v), o)).collect());
            return Ok(self.pow_(&s, &self.op_div(&self.one(), o)));
        }
        if (m.rows == 0 || m.cols == 0)
            && (is_int(ord, 1) || is_int(ord, 2) || is_special(ord, Special::Infinity))
        {
            return Ok(self.zero());
        }
        let abs_sums = |rows: bool| -> MResult<Expr> {
            let sums: Vec<Expr> = if rows {
                (0..m.rows)
                    .map(|i| self.op_sum(m.row(i).iter().map(|x| self.abs_stored(x))))
                    .collect()
            } else {
                (0..m.cols)
                    .map(|j| self.op_sum(m.col(j).iter().map(|x| self.abs_stored(x))))
                    .collect()
            };
            Ok(self.func(Func::Max, &sums)?)
        };
        if is_int(ord, 1) {
            return abs_sums(false);
        }
        if is_int(ord, 2) {
            return Ok(self.func(Func::Max, &self.matrix_singular_values(m)?)?);
        }
        if is_int(ord, -2) {
            return Ok(self.func(Func::Min, &self.proper_singular_values(m)?)?);
        }
        if is_special(ord, Special::Infinity) {
            return abs_sums(true);
        }
        if ord.is_none() {
            return self.matrix_norm(&m.vec(), Some(&self.int(2)));
        }
        Err(MatrixError::NotImplemented(
            "Matrix Norms under development".into(),
        ))
    }
}

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub(crate) trait AnalyticContextInternal {
    /// An entry of `M.applyfunc(abs)`: the zeros aren't stored.
    fn abs_stored(&self, x: &Expr) -> Expr;
}

impl AnalyticContextInternal for crate::Context {
    fn abs_stored(&self, x: &Expr) -> Expr {
        if stored(x) {
            self.func_(Func::Abs, vec![x.clone()])
        } else {
            x.clone()
        }
    }
}
