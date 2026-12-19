//! Van Vleck's method: the subresultants by triangularizing small
//! matrices of the coefficients with Dodgson-Bareiss pivots
//! (`subresultants_vv`, `subresultants_vv_2`).
#[allow(unused_imports)]
use crate::prelude::*;

use super::{Rows, Start};
use crate::Result;
use crate::error::Error;
use crate::expr::Expr;

/// `rotate_r(L, k)`: rotated right by `k` (`k` steps of SymPy's loop, a
/// whole number of turns skipped).
pub fn rotate_r<T: Clone>(l: &[T], k: usize) -> Vec<T> {
    let mut ll = l.to_vec();
    if !ll.is_empty() {
        ll.rotate_right(k % l.len());
    }
    ll
}

/// `rotate_l(L, k)`: rotated left by `k`. (SymPy inserts each element
/// before the last, which is what is ported: a turn of the first `n - 1`
/// items with the last one fixed.)
pub fn rotate_l<T: Clone>(l: &[T], k: usize) -> Vec<T> {
    let mut ll = l.to_vec();
    let n = ll.len();
    if n >= 2 {
        ll[..n - 1].rotate_left(k % (n - 1));
    }
    ll
}

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub trait SubresultantsQqZzVvContext {
    /// `pivot(M, i, j)`: the entries below `M[i, j]` zeroed by
    /// Dodgson-Bareiss's integer preserving steps.
    fn sr_pivot(&self, m: &Rows, i: usize, j: usize) -> Rows;
    /// `subresultants_vv(p, q, x, method)`.
    fn subresultants_vv(&self, p: &Expr, q: &Expr, x: &Expr) -> Result<Vec<Expr>>;
    /// `subresultants_vv_2(p, q, x)`.
    fn subresultants_vv_2(&self, p: &Expr, q: &Expr, x: &Expr) -> Result<Vec<Expr>>;
}

impl SubresultantsQqZzVvContext for crate::Context {
    fn sr_pivot(&self, m: &Rows, i: usize, j: usize) -> Rows {
        let mut ma = m.clone();
        for r in i + 1..ma.nrows() {
            if !ma.rows[r][j].is_zero() {
                for c in j + 1..ma.cols {
                    let v = self.sub_(
                        &self.mul_(vec![ma.rows[i][j].clone(), ma.rows[r][c].clone()]),
                        &self.mul_(vec![ma.rows[i][c].clone(), ma.rows[r][j].clone()]),
                    );
                    ma.rows[r][c] = v;
                }
                ma.rows[r][j] = self.zero();
            }
        }
        ma
    }
    fn subresultants_vv(&self, p: &Expr, q: &Expr, x: &Expr) -> Result<Vec<Expr>> {
        let (f, g, n, m) = match self.sr_start(p, q, x)? {
            Start::Done(v) => return Ok(v),
            Start::Go(f, g, n, m) => (f, g, n, m),
        };
        let (mut deg_f, mut deg_g) = (n, m);
        let s1 = self.sylvester(&f, &g, x, 1)?;
        let mut s2 = self.sylvester(&f, &g, x, 2)?;
        let mut sr = vec![f.clone(), g.clone()];
        let col_num = 2 * n as usize;
        let mut row0 = self.padded_row(&f, x, col_num)?;
        let mut row1 = self.padded_row(&g, x, col_num)?;
        let set_row = |s2: &mut Rows, r: usize, v: Vec<Expr>| -> Result<()> {
            match s2.rows.get_mut(r) {
                Some(slot) => {
                    *slot = v;
                    Ok(())
                }
                None => Err(Error::Index("Index out of range".into())),
            }
        };
        let mut r: usize = 2;
        if deg_f - deg_g > 1 {
            r = 1;
            for i in 0..(deg_f - deg_g - 1) as usize {
                set_row(&mut s2, r + i, rotate_r(&row0, i + 1))?;
            }
            r += (deg_f - deg_g - 1) as usize;
            for i in 0..(deg_f - deg_g) as usize {
                set_row(&mut s2, r + i, rotate_r(&row1, r + i))?;
            }
            r += (deg_f - deg_g) as usize;
        }
        if deg_f == deg_g {
            r = 0;
        }
        while deg_g > 0 {
            let Some((mm, d, poly, temp2, sign_value)) =
                self.vv_step(x, (n, m), &s1, (deg_f, deg_g), &row0, &row1, col_num)?
            else {
                break;
            };
            row0 = mm.rows[0].clone();
            for i in 0..(deg_g - d) as usize {
                set_row(&mut s2, r + i, rotate_r(&row0, r + i))?;
            }
            r += (deg_g - d) as usize;
            let last = &mm.rows[mm.nrows() - 1];
            row1 = rotate_l(last, (deg_f - d) as usize)
                .iter()
                .map(|e| self.mul_(vec![self.div_(e, &temp2), sign_value.clone()]))
                .collect();
            for i in 0..(deg_g - d) as usize {
                set_row(&mut s2, r + i, rotate_r(&row1, r + i))?;
            }
            r += (deg_g - d) as usize;
            (deg_f, deg_g) = (deg_g, d);
            sr.push(poly);
        }
        Ok(sr)
    }
    fn subresultants_vv_2(&self, p: &Expr, q: &Expr, x: &Expr) -> Result<Vec<Expr>> {
        let (f, g, n, m) = match self.sr_start(p, q, x)? {
            Start::Done(v) => return Ok(v),
            Start::Go(f, g, n, m) => (f, g, n, m),
        };
        let (mut deg_f, mut deg_g) = (n, m);
        let s1 = self.sylvester(&f, &g, x, 1)?;
        let mut sr = vec![f.clone(), g.clone()];
        let col_num = 2 * n as usize;
        let mut row0 = self.padded_row(&f, x, col_num)?;
        let mut row1 = self.padded_row(&g, x, col_num)?;
        while deg_g > 0 {
            let Some((_, d, poly, _, _)) =
                self.vv_step(x, (n, m), &s1, (deg_f, deg_g), &row0, &row1, col_num)?
            else {
                return Ok(sr);
            };
            sr.push(poly.clone());
            (deg_f, deg_g) = (deg_g, d);
            row0 = row1;
            row1 = self.padded_row(&poly, x, col_num)?;
        }
        Ok(sr)
    }
}

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub(crate) trait SubresultantsQqZzVvContextInternal {
    /// `row2poly(row, deg, x)`: the polynomial of degree `deg` of a row's
    /// entries from its first nonzero one.
    fn row2poly(&self, row: &[Expr], deg: i64, x: &Expr) -> Result<Expr>;
    /// `create_ma(deg_f, deg_g, row1, row2, col_num)`.
    fn create_ma(
        &self,
        deg_f: i64,
        deg_g: i64,
        row1: &[Expr],
        row2: &[Expr],
        col_num: usize,
    ) -> Rows;
    /// `find_degree(M, deg_f)`: the degree of the last row's polynomial,
    /// `None` when it is zero.
    fn find_degree(&self, m: &Rows, deg_f: i64) -> Option<i64>;
    /// `Poly(f, x, domain=QQ).all_coeffs()` padded with zeros to `n`.
    fn padded_row(&self, f: &Expr, x: &Expr, n: usize) -> Result<Vec<Expr>>;
    /// The triangularization of `create_ma`'s matrix and the next
    /// subresultant: `(M, d, poly)`, or `None` when the remainder is zero.
    #[allow(clippy::type_complexity, clippy::too_many_arguments)]
    fn vv_step(
        &self,
        x: &Expr,
        _: (i64, i64),
        s1: &Rows,
        _: (i64, i64),
        row0: &[Expr],
        row1: &[Expr],
        col_num: usize,
    ) -> Result<Option<(Rows, i64, Expr, Expr, Expr)>>;
}

impl SubresultantsQqZzVvContextInternal for crate::Context {
    fn row2poly(&self, row: &[Expr], deg: i64, x: &Expr) -> Result<Expr> {
        let mut k = 0;
        while row.get(k).is_some_and(|e| e.is_zero()) {
            k += 1;
        }
        let leng = row.len();
        let mut coeffs = vec![];
        for j in 0..=deg as usize {
            if k + j <= leng {
                let e = row
                    .get(k + j)
                    .ok_or_else(|| Error::Index("list index out of range".into()))?;
                coeffs.push(e.clone());
            }
        }
        self.sr_from_coeffs(&coeffs, x)
    }
    fn create_ma(
        &self,
        deg_f: i64,
        deg_g: i64,
        row1: &[Expr],
        row2: &[Expr],
        col_num: usize,
    ) -> Rows {
        let n = (deg_f - deg_g + 2) as usize;
        let mut m = Rows::zeros(self, n, col_num);
        for i in 0..n - 1 {
            m.rows[i] = rotate_r(row1, i);
        }
        m.rows[n - 1] = row2.to_vec();
        m
    }
    fn find_degree(&self, m: &Rows, deg_f: i64) -> Option<i64> {
        let mut j = deg_f;
        let last = &m.rows[m.nrows() - 1];
        for e in last.iter().take(m.cols) {
            if e.is_zero() {
                j -= 1;
            } else {
                return Some(j.max(0));
            }
        }
        None
    }
    fn padded_row(&self, f: &Expr, x: &Expr, n: usize) -> Result<Vec<Expr>> {
        let mut row = self.sr_all_coeffs(f, x, true)?;
        while row.len() < n {
            row.push(self.zero());
        }
        Ok(row)
    }
    #[allow(clippy::type_complexity, clippy::too_many_arguments)]
    fn vv_step(
        &self,
        x: &Expr,
        (n, m): (i64, i64),
        s1: &Rows,
        (deg_f, deg_g): (i64, i64),
        row0: &[Expr],
        row1: &[Expr],
        col_num: usize,
    ) -> Result<Option<(Rows, i64, Expr, Expr, Expr)>> {
        let mut mm = self.create_ma(deg_f, deg_g, row1, row0, col_num);
        for i in 0..(deg_f - deg_g + 1) as usize {
            mm = self.sr_pivot(&mm, i, i);
        }
        let Some(d) = self.find_degree(&mm, deg_f) else {
            return Ok(None);
        };
        let exp_deg = deg_g - 1;
        let sign_value = self.correct_sign(n, m, s1, exp_deg, exp_deg - d)?;
        let last = mm.rows[mm.nrows() - 1].clone();
        let poly = self.row2poly(&last, d, x)?;
        let temp2 = self.sr_lc(&poly, Some(x))?;
        let poly =
            self.sr_simplify(&self.mul_(vec![self.div_(&poly, &temp2), sign_value.clone()]))?;
        Ok(Some((mm, d, poly, temp2, sign_value)))
    }
}
