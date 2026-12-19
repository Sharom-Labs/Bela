//! `DixonResultant`: the Dixon polynomial and matrix of `n + 1`
//! polynomials in `n` variables, and the Kapur-Saxena-Yang projection
//! operator (the KSY Dixon resultant).
#[allow(unused_imports)]
use crate::prelude::*;
use bela_polytools::prelude::PolyApiRepresentationContext as _;
#[allow(unused_imports)]
use bela_polytools::prelude::*;

use super::value_error;
use crate::error::{Error, Result};
use crate::expr::Expr;
use crate::indexed::{self, Kind};
use crate::matrix_data::{DetMethod, Matrix, ZeroTest};
use bela_polytools::poly::Poly;

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub trait MultivariateResultantsDixonContext {
    /// `[IndexedBase("alpha")[i] for i in range(n)]`.
    fn dixon_dummy_variables(&self, n: usize) -> Result<Vec<Expr>>;
    /// `[max(degree_list(poly)[i] for poly in polynomials) for i in
    /// range(n)]`, `None` for `-oo`.
    fn dixon_max_degrees(&self, polys: &[Expr], n: usize) -> Result<Vec<Option<i64>>>;
    /// `get_dixon_polynomial()`: `det(A) / prod(x_i - alpha_i)`, factored,
    /// as a polynomial in the `alpha`s; the rows of `A` are the
    /// polynomials with ever more variables replaced by their `alpha`.
    fn dixon_polynomial(&self, polys: &[Expr], vars: &[Expr], dummies: &[Expr]) -> Result<Poly>;
    /// `get_max_degrees(polynomial)`: the largest degree of each variable
    /// in the coefficients of the Dixon polynomial.
    fn dixon_coeff_max_degrees(&self, f: &Poly, vars: &[Expr]) -> Result<Vec<Option<i64>>>;
    /// `get_dixon_matrix(polynomial)`: the coefficients of the Dixon
    /// polynomial's coefficients, by the monomials of bounded degree in
    /// decreasing `lex` order, without the zero columns when it isn't
    /// square.
    fn dixon_matrix(&self, f: &Poly, vars: &[Expr]) -> Result<Matrix>;
    /// `KSY_precondition(matrix)`: the last nonzero row of the reduced
    /// row echelon form is `[0, ..., 0, 1]`.
    fn ksy_precondition(&self, m: &Matrix) -> Result<bool>;
    /// `delete_zero_rows_and_columns(matrix)`: without the rows and columns
    /// known to be zero.
    fn delete_zero_rows_and_columns(&self, m: &Matrix) -> Matrix;
    /// `product_leading_entries(matrix)`: the product of each row's first
    /// nonzero entry.
    fn product_leading_entries(&self, m: &Matrix) -> Expr;
    /// `get_KSY_Dixon_resultant(matrix)`: the product of the leading
    /// entries of `U` in the LU decomposition of the matrix without its
    /// zero rows and columns.
    fn ksy_dixon_resultant(&self, m: &Matrix) -> Result<Expr>;
}

impl MultivariateResultantsDixonContext for crate::Context {
    fn dixon_dummy_variables(&self, n: usize) -> Result<Vec<Expr>> {
        let alpha = self.symbol_with("alpha", &[])?;
        let base = indexed::construct(self, Kind::Base, vec![alpha], vec![])?;
        (0..n)
            .map(|i| {
                indexed::construct(
                    self,
                    Kind::Indexed,
                    vec![base.clone(), self.int(i as i64)],
                    vec![],
                )
            })
            .collect()
    }
    fn dixon_max_degrees(&self, polys: &[Expr], n: usize) -> Result<Vec<Option<i64>>> {
        let lists = polys
            .iter()
            .map(|p| Ok(self.mr_degree_list(&self.mr_poly(p, &[])?)))
            .collect::<Result<Vec<_>>>()?;
        (0..n)
            .map(|i| {
                let mut best: Option<Option<i64>> = None;
                for l in &lists {
                    let d = *l
                        .get(i)
                        .ok_or_else(|| Error::Index("tuple index out of range".into()))?;
                    best = Some(match best {
                        Some(b) if b >= d => b,
                        _ => d,
                    });
                }
                best.ok_or_else(|| value_error("max() iterable argument is empty"))
            })
            .collect()
    }
    fn dixon_polynomial(&self, polys: &[Expr], vars: &[Expr], dummies: &[Expr]) -> Result<Poly> {
        let n = vars.len();
        if polys.len() != n + 1 {
            return Err(value_error("Method invalid for given combination."));
        }
        let mut data = polys.to_vec();
        for idx in 0..n {
            for f in polys {
                let mut g = f.clone();
                for (v, d) in vars[..=idx].iter().zip(dummies) {
                    g = self.subs(&g, v, d)?;
                }
                data.push(g);
            }
        }
        let a = Matrix::new(n + 1, n + 1, data);
        let det = crate::matrix_algorithms::algorithms().det_with_zero(
            self,
            &a,
            DetMethod::Bareiss,
            ZeroTest::ExpandMul,
        )?;
        let diffs = vars
            .iter()
            .zip(dummies)
            .map(|(a, b)| self.sub(a, b))
            .collect::<Result<Vec<_>>>()?;
        let prod = self.mul_(diffs);
        let f = self.factor(&self.div(&det, &prod)?, &[])?;
        self.mr_poly(&f, dummies)
    }
    fn dixon_coeff_max_degrees(&self, f: &Poly, vars: &[Expr]) -> Result<Vec<Option<i64>>> {
        let mut out: Option<Vec<Option<i64>>> = None;
        for (_, c) in self.poly_terms(f) {
            let d = self.mr_degree_list(&self.mr_poly(&c, vars)?);
            out = Some(match out {
                None => d,
                Some(o) => o.into_iter().zip(d).map(|(a, b)| a.max(b)).collect(),
            });
        }
        Ok(out.unwrap_or_default())
    }
    fn dixon_matrix(&self, f: &Poly, vars: &[Expr]) -> Result<Matrix> {
        let max = self.dixon_coeff_max_degrees(f, vars)?;
        // `itermonomials(variables, max_degrees)`, sorted by `lex`.
        let mut monoms: Vec<Vec<usize>> = vec![vec![]];
        for d in &max {
            let d = d.unwrap_or(-1);
            let mut next = vec![];
            for m in &monoms {
                for e in 0..=d.max(-1) {
                    let mut m = m.clone();
                    m.push(e as usize);
                    next.push(m);
                }
            }
            monoms = next;
        }
        monoms.sort_by(|a, b| b.cmp(a));
        let coeffs = self.poly_terms(f);
        let mut data = vec![];
        for (_, c) in &coeffs {
            let p = self.mr_poly(c, vars)?;
            for m in &monoms {
                data.push(self.mr_coeff_monomial(&p, m));
            }
        }
        let m = Matrix::new(coeffs.len(), monoms.len(), data);
        if m.rows == m.cols {
            return Ok(m);
        }
        let keep: Vec<usize> = (0..m.cols)
            .filter(|&j| (0..m.rows).any(|i| !m.get(i, j).is_zero()))
            .collect();
        let rows: Vec<usize> = (0..m.rows).collect();
        Ok(m.extract(&rows, &keep))
    }
    fn ksy_precondition(&self, m: &Matrix) -> Result<bool> {
        if self.mr_is_zero_matrix(m) == Some(true) {
            return Ok(false);
        }
        let (r, _) =
            crate::matrix_algorithms::algorithms().rref(self, m, true, ZeroTest::IsZero)?;
        let r = self.mr_simplify(&r)?;
        let rows: Vec<usize> = (0..m.rows)
            .filter(|&i| (0..m.cols).any(|j| !r.get(i, j).is_zero()))
            .collect();
        let Some(&last) = rows.last() else {
            return Err(Error::Index("Index out of range: a[-1]".into()));
        };
        let n = m.cols;
        Ok((0..n).all(|j| {
            let e = r.get(last, j);
            if j + 1 == n { e.is_one() } else { e.is_zero() }
        }))
    }
    fn delete_zero_rows_and_columns(&self, m: &Matrix) -> Matrix {
        let zero = |es: Vec<&Expr>| {
            let row = Matrix::new(1, es.len(), es.into_iter().cloned().collect());
            self.mr_is_zero_matrix(&row) == Some(true)
        };
        let rows: Vec<usize> = (0..m.rows)
            .filter(|&i| !zero((0..m.cols).map(|j| m.get(i, j)).collect()))
            .collect();
        let cols: Vec<usize> = (0..m.cols)
            .filter(|&j| !zero((0..m.rows).map(|i| m.get(i, j)).collect()))
            .collect();
        m.extract(&rows, &cols)
    }
    fn product_leading_entries(&self, m: &Matrix) -> Expr {
        let mut res = self.one();
        for i in 0..m.rows {
            if let Some(e) = (0..m.cols).map(|j| m.get(i, j)).find(|e| !e.is_zero()) {
                res = self.op_mul(&res, e);
            }
        }
        res
    }
    fn ksy_dixon_resultant(&self, m: &Matrix) -> Result<Expr> {
        let m = self.delete_zero_rows_and_columns(m);
        let (lu, _) = crate::matrix_algorithms::algorithms().lu_decomposition(self, &m, false)?;
        let u = Matrix::new(
            m.rows,
            m.cols,
            (0..m.rows)
                .flat_map(|i| (0..m.cols).map(move |j| (i, j)))
                .map(|(i, j)| {
                    if i <= j {
                        lu.get(i, j).clone()
                    } else {
                        self.zero()
                    }
                })
                .collect(),
        );
        let u = self.delete_zero_rows_and_columns(&self.mr_simplify(&u)?);
        Ok(self.product_leading_entries(&u))
    }
}

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub(crate) trait MultivariateResultantsDixonContextInternal {
    /// `M.is_zero_matrix`: fuzzy, `None` when an entry is undecided.
    fn mr_is_zero_matrix(&self, m: &Matrix) -> Option<bool>;
    /// `simplify(M)`: each entry simplified.
    fn mr_simplify(&self, m: &Matrix) -> Result<Matrix>;
}

impl MultivariateResultantsDixonContextInternal for crate::Context {
    fn mr_is_zero_matrix(&self, m: &Matrix) -> Option<bool> {
        let mut out = Some(true);
        for e in &m.data {
            match self.is_zero_fact(e) {
                Some(false) => return Some(false),
                None => out = None,
                Some(true) => {}
            }
        }
        out
    }
    fn mr_simplify(&self, m: &Matrix) -> Result<Matrix> {
        let data = m
            .data
            .iter()
            .map(|e| self.simplify(e, Default::default()))
            .collect::<Result<Vec<_>>>()?;
        Ok(Matrix::new(m.rows, m.cols, data))
    }
}
