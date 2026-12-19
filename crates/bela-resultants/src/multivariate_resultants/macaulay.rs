//! `MacaulayResultant`: the Macaulay matrix of `n` homogeneous
//! polynomials in `n` variables (the numerator of the resultant) and its
//! submatrix of the non-reduced monomials (the denominator).
#[allow(unused_imports)]
use crate::prelude::*;
#[allow(unused_imports)]
use bela_polytools::prelude::*;

use num_bigint::BigInt;

use super::value_error;
use crate::error::{Error, Result};
use crate::expr::Expr;
use crate::matrix_data::Matrix;

/// `combinations_with_replacement(range(n), degree)` as exponent vectors,
/// in decreasing `lex` order (`get_monomials_of_certain_degree`'s sort).
pub fn monomials_of_degree(n: usize, degree: usize) -> Vec<Vec<usize>> {
    fn go(n: usize, left: usize, i: usize, cur: &mut Vec<usize>, out: &mut Vec<Vec<usize>>) {
        if i + 1 == n {
            cur.push(left);
            out.push(cur.clone());
            cur.pop();
            return;
        }
        for e in (0..=left).rev() {
            cur.push(e);
            go(n, left - e, i + 1, cur, out);
            cur.pop();
        }
    }
    let mut out = vec![];
    if n == 0 {
        if degree == 0 {
            out.push(vec![]);
        }
        return out;
    }
    go(n, degree, 0, &mut vec![], &mut out);
    out
}

/// `combinations_with_replacement`'s `ValueError` for a negative length.
fn negative_r() -> Error {
    value_error("r must be non-negative")
}

/// The state of a `MacaulayResultant`: the total degrees of the
/// polynomials and the monomials of degree `degree_m`.
#[derive(Clone, Debug)]
pub struct Macaulay {
    pub polys: Vec<Expr>,
    pub vars: Vec<Expr>,
    pub degrees: Vec<usize>,
    pub degree_m: usize,
    pub monomial_set: Vec<Vec<usize>>,
}

impl Macaulay {
    /// `self.degrees[i]` (`IndexError` past the polynomials).
    fn degree(&self, i: usize) -> Result<usize> {
        self.degrees
            .get(i)
            .copied()
            .ok_or_else(|| Error::Index("list index out of range".into()))
    }

    /// `self.polynomials[i]`.
    fn poly(&self, i: usize) -> Result<&Expr> {
        self.polys
            .get(i)
            .ok_or_else(|| Error::Index("list index out of range".into()))
    }
}

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub trait MultivariateResultantsMacaulayContext {
    /// `MacaulayResultant(polynomials, variables)`.
    fn macaulay_new(&self, polys: &[Expr], vars: &[Expr]) -> Result<Macaulay>;
    /// The monomials of the exponent vectors.
    fn macaulay_monomials(&self, vars: &[Expr], ms: &[Vec<usize>]) -> Vec<Expr>;
    /// `get_row_coefficients()`: for each polynomial, the multipliers of
    /// degree `degree_m - d_i` not divisible by `x_j**d_j` for `j < i`.
    fn macaulay_row_coefficients(&self, s: &Macaulay) -> Result<Vec<Vec<Vec<usize>>>>;
    /// `get_matrix()`: the coefficients of each multiplied polynomial by
    /// the monomials of degree `degree_m`.
    fn macaulay_matrix(&self, s: &Macaulay) -> Result<Matrix>;
    /// `get_reduced_nonreduced()`: the indices of the monomials divisible
    /// by fewer than `n - 1` of the `x_i**d_i`, and of the others.
    fn macaulay_reduced_nonreduced(&self, s: &Macaulay) -> Result<(Vec<usize>, Vec<usize>)>;
    /// `get_submatrix(matrix)`: the non-reduced columns of the rows whose
    /// reduced part has none of the `a_i` (the coefficients of
    /// `x_i**d_i`).
    fn macaulay_submatrix(&self, s: &Macaulay, m: &Matrix) -> Result<Matrix>;
    /// `get_size()`: `binomial(degree_m + n - 1, n - 1)`.
    fn macaulay_size(&self, s: &Macaulay) -> Expr;
}

impl MultivariateResultantsMacaulayContext for crate::Context {
    fn macaulay_new(&self, polys: &[Expr], vars: &[Expr]) -> Result<Macaulay> {
        let mut degrees = vec![];
        for f in polys {
            let p = self.mr_poly(f, vars)?;
            let d = self
                .poly_terms(&p)
                .iter()
                .filter(|(_, c)| !c.is_zero())
                .map(|(m, _)| m.iter().sum::<usize>())
                .max();
            // `total_degree` of the zero polynomial is 0.
            degrees.push(d.unwrap_or(0));
        }
        let degree_m = 1 + degrees.iter().map(|&d| d as i64 - 1).sum::<i64>();
        let degree_m = usize::try_from(degree_m).map_err(|_| negative_r())?;
        Ok(Macaulay {
            polys: polys.to_vec(),
            vars: vars.to_vec(),
            monomial_set: monomials_of_degree(vars.len(), degree_m),
            degrees,
            degree_m,
        })
    }
    fn macaulay_monomials(&self, vars: &[Expr], ms: &[Vec<usize>]) -> Vec<Expr> {
        ms.iter().map(|m| self.mr_monomial(vars, m)).collect()
    }
    fn macaulay_row_coefficients(&self, s: &Macaulay) -> Result<Vec<Vec<Vec<usize>>>> {
        let n = s.vars.len();
        let mut out = vec![];
        for i in 0..n {
            let degree = s
                .degree_m
                .checked_sub(s.degree(i)?)
                .ok_or_else(negative_r)?;
            let rows = monomials_of_degree(n, degree)
                .into_iter()
                .filter(|m| (0..i).all(|j| m[j] < s.degrees[j]))
                .collect();
            out.push(rows);
        }
        Ok(out)
    }
    fn macaulay_matrix(&self, s: &Macaulay) -> Result<Matrix> {
        let mut data = vec![];
        let mut rows = 0;
        for (i, mults) in self.macaulay_row_coefficients(s)?.iter().enumerate() {
            for m in mults {
                let f = self.op_mul(s.poly(i)?, &self.mr_monomial(&s.vars, m));
                let p = self.mr_poly(&f, &s.vars)?;
                for mono in &s.monomial_set {
                    data.push(self.mr_coeff_monomial(&p, mono));
                }
                rows += 1;
            }
        }
        Ok(Matrix::new(rows, s.monomial_set.len(), data))
    }
    fn macaulay_reduced_nonreduced(&self, s: &Macaulay) -> Result<(Vec<usize>, Vec<usize>)> {
        let n = s.vars.len();
        let (mut reduced, mut non_reduced) = (vec![], vec![]);
        for (k, m) in s.monomial_set.iter().enumerate() {
            let mut count = 0;
            for (i, &e) in m.iter().enumerate() {
                if e >= s.degree(i)? {
                    count += 1;
                }
            }
            if count + 1 < n {
                reduced.push(k);
            } else {
                non_reduced.push(k);
            }
        }
        Ok((reduced, non_reduced))
    }
    fn macaulay_submatrix(&self, s: &Macaulay, m: &Matrix) -> Result<Matrix> {
        let (reduced, non_reduced) = self.macaulay_reduced_nonreduced(s)?;
        if reduced.is_empty() {
            return Ok(Matrix::new(1, 1, vec![self.one()]));
        }
        let mut ais = vec![];
        for (i, v) in s.vars.iter().enumerate() {
            let x = self.pow_(v, &self.int(s.degree(i)? as i64));
            ais.push(self.expr_coeff(s.poly(i)?, &x));
        }
        if reduced.iter().chain(&non_reduced).any(|&c| c >= m.cols) {
            return Err(Error::Index("index out of range".into()));
        }
        let keep: Vec<usize> = (0..m.rows)
            .filter(|&r| {
                !ais.iter()
                    .any(|a| reduced.iter().any(|&c| m.get(r, c) == a))
            })
            .collect();
        Ok(m.extract(&keep, &non_reduced))
    }
    fn macaulay_size(&self, s: &Macaulay) -> Expr {
        let n = s.vars.len();
        if n == 0 {
            // `binomial(degree_m - 1, -1)`.
            return self.zero();
        }
        let (top, k) = ((s.degree_m + n).saturating_sub(1), n.saturating_sub(1));
        let mut b = BigInt::from(1);
        for i in 0..k {
            b = b * BigInt::from(top - i) / BigInt::from(i + 1);
        }
        self.integer(b)
    }
}
