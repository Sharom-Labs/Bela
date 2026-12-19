//! Sylvester's and Bézout's matrices and the (modified) subresultants as
//! determinants of their submatrices.
#[allow(unused_imports)]
use crate::prelude::*;
use bela_polytools::prelude::PolyApiRepresentationContext as _;
#[allow(unused_imports)]
use bela_polytools::prelude::*;

use super::{Rows, Start, negative, pop_nan_or_zero};
use crate::Result;
use crate::error::Error;
use crate::expr::Expr;

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub trait SubresultantsQqZzMatricesContext {
    /// `sylvester(f, g, x, method)`: Sylvester's matrix of 1840 (`method`
    /// 1) or of 1853 (2).
    fn sylvester(&self, f: &Expr, g: &Expr, x: &Expr, method: i64) -> Result<Rows>;
    /// `process_matrix_output(poly_seq, x)`: without the zero polynomials
    /// and those of the same degree as the one before.
    fn process_matrix_output(&self, poly_seq: &[Expr], x: &Expr) -> Result<Vec<Expr>>;
    /// `subresultants_sylv(f, g, x)`: the subresultants as determinants of
    /// submatrices of `sylvester(f, g, x, 1)`.
    fn subresultants_sylv(&self, f: &Expr, g: &Expr, x: &Expr) -> Result<Vec<Expr>>;
    /// `modified_subresultants_sylv(f, g, x)`: from `sylvester(f, g, x, 2)`.
    fn modified_subresultants_sylv(&self, f: &Expr, g: &Expr, x: &Expr) -> Result<Vec<Expr>>;
    /// `res(f, g, x)`: the resultant, `det(sylvester(f, g, x))`.
    fn sr_res(&self, f: &Expr, g: &Expr, x: &Expr) -> Result<Expr>;
    /// `bezout(p, q, x, method)`: Bézout's matrix (`'bz'`), or turned so
    /// the leading coefficients come first (`'prs'`).
    fn bezout(&self, p: &Expr, q: &Expr, x: &Expr, prs: bool) -> Result<Rows>;
    /// `backward_eye(n)`: the identity with its rows reversed.
    fn backward_eye(&self, n: usize) -> Rows;
    /// `subresultants_bezout(p, q, x)`.
    fn subresultants_bezout(&self, p: &Expr, q: &Expr, x: &Expr) -> Result<Vec<Expr>>;
    /// `modified_subresultants_bezout(p, q, x)`.
    fn modified_subresultants_bezout(&self, p: &Expr, q: &Expr, x: &Expr) -> Result<Vec<Expr>>;
    /// `correct_sign(deg_f, deg_g, s1, rdel, cdel)`: the determinant of a
    /// submatrix of `sylvester(f, g, x, 1)` with the sign of a
    /// subresultant.
    fn correct_sign(&self, deg_f: i64, deg_g: i64, s1: &Rows, rdel: i64, cdel: i64)
    -> Result<Expr>;
    /// `subresultants_rem(p, q, x)`: the remainders made subresultants by
    /// `correct_sign`.
    fn subresultants_rem(&self, p: &Expr, q: &Expr, x: &Expr) -> Result<Vec<Expr>>;
}

impl SubresultantsQqZzMatricesContext for crate::Context {
    fn sylvester(&self, f: &Expr, g: &Expr, x: &Expr, method: i64) -> Result<Rows> {
        let gens = std::slice::from_ref(x);
        let m = self.sr_degree_poly(f, gens)?;
        let n = self.sr_degree_poly(g, gens)?;
        if let Some(r) = self.degenerate_matrix(m, n) {
            return Ok(r);
        }
        let (m, n) = (m.unwrap() as usize, n.unwrap() as usize);
        let mut fp = self.sr_all_coeffs(f, x, false)?;
        let mut gp = self.sr_all_coeffs(g, x, false)?;
        if method <= 1 {
            let mut mat = Rows::zeros(self, m + n, m + n);
            for i in 0..n {
                for (j, c) in fp.iter().enumerate() {
                    mat.rows[i][i + j] = c.clone();
                }
            }
            for (k, i) in (n..m + n).enumerate() {
                for (j, c) in gp.iter().enumerate() {
                    mat.rows[i][k + j] = c.clone();
                }
            }
            return Ok(mat);
        }
        if fp.len() < gp.len() {
            let pad = vec![self.zero(); gp.len() - fp.len()];
            fp.splice(0..0, pad);
        } else {
            let pad = vec![self.zero(); fp.len() - gp.len()];
            gp.splice(0..0, pad);
        }
        let mx = m.max(n);
        let mut mat = Rows::zeros(self, 2 * mx, 2 * mx);
        for k in 0..mx {
            for (j, c) in fp.iter().enumerate() {
                mat.rows[2 * k][k + j] = c.clone();
            }
            for (j, c) in gp.iter().enumerate() {
                mat.rows[2 * k + 1][k + j] = c.clone();
            }
        }
        Ok(mat)
    }
    fn process_matrix_output(&self, poly_seq: &[Expr], x: &Expr) -> Result<Vec<Expr>> {
        let mut l = poly_seq.to_vec();
        let mut d = self.sr_degree(&l[1], x)?;
        let mut i: i64 = 2;
        while (i as usize) < l.len() {
            let d_i = self.sr_degree(&l[i as usize], x)?;
            if negative(d_i) {
                l.remove(i as usize);
                i -= 1;
            }
            if d == d_i {
                l.remove(i as usize);
                i -= 1;
            }
            if !negative(d_i) {
                d = d_i;
            }
            i += 1;
        }
        Ok(l)
    }
    fn subresultants_sylv(&self, f: &Expr, g: &Expr, x: &Expr) -> Result<Vec<Expr>> {
        let (f, g, n, m) = match self.sr_start(f, g, x)? {
            Start::Done(v) => return Ok(v),
            Start::Go(f, g, n, m) => (f, g, n as usize, m as usize),
        };
        let mut sr = vec![f.clone(), g.clone()];
        let s = self.sylvester(&f, &g, x, 1)?;
        let mut j = m as i64 - 1;
        while j > 0 {
            let ju = j as usize;
            let mut sp = s.clone();
            for _ in m + n - ju..m + n {
                sp.row_del(m + n - ju);
            }
            for _ in m - ju..m {
                sp.row_del(m - ju);
            }
            let k = sp.nrows();
            let mut coeffs = vec![];
            for l in 0..=ju {
                coeffs.push(self.sr_det(&sp.cols_slice(0, k))?);
                sp.col_swap(k - 1, k + l);
            }
            sr.push(self.sr_from_coeffs(&coeffs, x)?);
            j -= 1;
        }
        sr.push(self.sr_det(&s)?);
        self.process_matrix_output(&sr, x)
    }
    fn modified_subresultants_sylv(&self, f: &Expr, g: &Expr, x: &Expr) -> Result<Vec<Expr>> {
        let (f, g, n, m) = match self.sr_start(f, g, x)? {
            Start::Done(v) => return Ok(v),
            Start::Go(f, g, n, m) => (f, g, n as usize, m as usize),
        };
        let mut sr = vec![f.clone(), g.clone()];
        let s = self.sylvester(&f, &g, x, 2)?;
        let mut j = m as i64 - 1;
        while j > 0 {
            let ju = j as usize;
            let mut sp = s.rows_slice(0, 2 * n - 2 * ju);
            let k = sp.nrows();
            let mut coeffs = vec![];
            for l in 0..=ju {
                coeffs.push(self.sr_det(&sp.cols_slice(0, k))?);
                sp.col_swap(k - 1, k + l);
            }
            sr.push(self.sr_from_coeffs(&coeffs, x)?);
            j -= 1;
        }
        sr.push(self.sr_det(&s)?);
        self.process_matrix_output(&sr, x)
    }
    fn sr_res(&self, f: &Expr, g: &Expr, x: &Expr) -> Result<Expr> {
        if f.is_zero() || g.is_zero() {
            return Err(Error::Polynomial(format!(
                "The resultant of {} and {} is not defined",
                crate::display::to_str(f),
                crate::display::to_str(g)
            )));
        }
        self.sr_det(&self.sylvester(f, g, x, 1)?)
    }
    fn bezout(&self, p: &Expr, q: &Expr, x: &Expr, prs: bool) -> Result<Rows> {
        let gens = std::slice::from_ref(x);
        let m = self.sr_degree_poly(p, gens)?;
        let n = self.sr_degree_poly(q, gens)?;
        if let Some(r) = self.degenerate_matrix(m, n) {
            return Ok(r);
        }
        let (m, n) = (m.unwrap() as usize, n.unwrap() as usize);
        let y = self.dummy(Some("y"), &[], None)?;
        let qy = self.subs(q, x, &y)?;
        let py = self.subs(p, x, &y)?;
        let expr = self.sub_(
            &self.mul_(vec![p.clone(), qy]),
            &self.mul_(vec![py, q.clone()]),
        );
        let quotient = self.sr_quo(&expr, &self.sub_(x, &y), &[])?;
        let poly = self.sr_poly(&quotient, &[x.clone(), y.clone()], None)?;
        let mx = m.max(n);
        let mut b = Rows::zeros(self, mx, mx);
        for i in 0..mx {
            for j in 0..mx {
                let v = self.poly_nth(&poly, &[i, j]);
                if prs {
                    b.rows[mx - 1 - i][mx - 1 - j] = v;
                } else {
                    b.rows[i][j] = v;
                }
            }
        }
        Ok(b)
    }
    fn backward_eye(&self, n: usize) -> Rows {
        let mut m = Rows::zeros(self, n, n);
        for i in 0..n {
            m.rows[i][i] = self.one();
        }
        for i in 0..n / 2 {
            m.row_swap(i, n - 1 - i);
        }
        m
    }
    fn subresultants_bezout(&self, p: &Expr, q: &Expr, x: &Expr) -> Result<Vec<Expr>> {
        self.bezout_sequence(p, q, x, false)
    }
    fn modified_subresultants_bezout(&self, p: &Expr, q: &Expr, x: &Expr) -> Result<Vec<Expr>> {
        self.bezout_sequence(p, q, x, true)
    }
    fn correct_sign(
        &self,
        deg_f: i64,
        deg_g: i64,
        s1: &Rows,
        rdel: i64,
        cdel: i64,
    ) -> Result<Expr> {
        let _ = deg_g;
        let mut m = s1.clone();
        let rows = m.nrows() as i64;
        let mut i = rows - deg_f - 1;
        while i > rows - deg_f - rdel - 1 {
            m.row_del(i as usize);
            i -= 1;
        }
        let rows = m.nrows() as i64;
        let mut i = rows - 1;
        while i > rows - rdel - 1 {
            m.row_del(i as usize);
            i -= 1;
        }
        for _ in 0..cdel {
            let last = m.nrows() - 1;
            m.col_del(last);
        }
        let k = m.nrows();
        self.sr_det(&m.cols_slice(0, k))
    }
    fn subresultants_rem(&self, p: &Expr, q: &Expr, x: &Expr) -> Result<Vec<Expr>> {
        let (f, g, n, m) = match self.sr_start(p, q, x)? {
            Start::Done(v) => return Ok(v),
            Start::Go(f, g, n, m) => (f, g, n, m),
        };
        let s1 = self.sylvester(&f, &g, x, 1)?;
        let mut sr = vec![f.clone(), g.clone()];
        let (mut p, mut q) = (p.clone(), q.clone());
        let mut deg_g = m;
        while deg_g > 0 {
            let r = self.sr_rem(&p, &q, Some(x), false)?;
            let Some(d) = self.sr_degree(&r, x)? else {
                return Ok(sr);
            };
            let exp_deg = deg_g - 1;
            let sign_value = self.correct_sign(n, m, &s1, exp_deg, exp_deg - d)?;
            let lc = self.sr_lc(&r, Some(x))?;
            let r = self.sr_simplify(&self.mul_(vec![self.div_(&r, &lc), sign_value]))?;
            sr.push(r.clone());
            deg_g = d;
            p = q;
            q = r;
        }
        pop_nan_or_zero(self, &mut sr);
        Ok(sr)
    }
}

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub(crate) trait SubresultantsQqZzMatricesContextInternal {
    /// The small cases of `sylvester` and `bezout`: `Matrix([])` or
    /// `Matrix([0])`, else `None`.
    fn degenerate_matrix(&self, m: Option<i64>, n: Option<i64>) -> Option<Rows>;
    /// `degree(Poly(f, x), x)`.
    fn sr_degree_poly(&self, f: &Expr, gens: &[Expr]) -> Result<Option<i64>>;
    /// The subresultants from the submatrices of `bezout(f, g, x, 'prs')`,
    /// `modified` or divided by `LC(f)**(deg f - deg g)` with the signs of
    /// subresultants.
    fn bezout_sequence(&self, p: &Expr, q: &Expr, x: &Expr, modified: bool) -> Result<Vec<Expr>>;
}

impl SubresultantsQqZzMatricesContextInternal for crate::Context {
    fn degenerate_matrix(&self, m: Option<i64>, n: Option<i64>) -> Option<Rows> {
        let (mn, nn) = (negative(m), negative(n));
        let (m0, n0) = (m == Some(0), n == Some(0));
        if (m == n && nn) || (m0 && n0) || (m0 && nn) || (mn && n0) {
            return Some(Rows::empty());
        }
        let (m1, n1) = (m.is_some_and(|d| d >= 1), n.is_some_and(|d| d >= 1));
        if (m1 && nn) || (mn && n1) {
            return Some(Rows {
                rows: vec![vec![self.zero()]],
                cols: 1,
            });
        }
        None
    }
    fn sr_degree_poly(&self, f: &Expr, gens: &[Expr]) -> Result<Option<i64>> {
        let p = self.sr_poly(f, gens, None)?;
        Ok(self.poly_degree(&p, 0))
    }
    fn bezout_sequence(&self, p: &Expr, q: &Expr, x: &Expr, modified: bool) -> Result<Vec<Expr>> {
        let (f, g, deg_f, deg_g) = match self.sr_start(p, q, x)? {
            Start::Done(v) => return Ok(v),
            Start::Go(f, g, n, m) => (f, g, n, m),
        };
        let mut sr = vec![f.clone(), g.clone()];
        let lcf = self.pow_(&self.sr_lc(&f, Some(x))?, &self.int(deg_f - deg_g));
        let b = self.bezout(&f, &g, x, true)?;
        let mut j: i64 = if deg_f > deg_g { 2 } else { 1 };
        while j <= deg_f {
            let ju = j as usize;
            let mut m = b.rows_slice(0, ju);
            let mut k = j - 1;
            let mut coeffs = vec![];
            while k < deg_f {
                coeffs.push(self.sr_det(&m.cols_slice(0, ju))?);
                if k < deg_f - 1 {
                    m.col_swap(ju - 1, (k + 1) as usize);
                }
                k += 1;
            }
            let poly = self.sr_from_coeffs(&coeffs, x)?;
            sr.push(if modified {
                poly
            } else {
                // `int((-1)**(j*(j-1)/2)) * (Poly(coeff_L, x) / F).as_expr()`
                let sign = self.sr_neg1_pow(j * (j - 1) / 2);
                self.mul_(vec![sign, self.div_(&poly, &lcf)])
            });
            j += 1;
        }
        self.process_matrix_output(&sr, x)
    }
}
