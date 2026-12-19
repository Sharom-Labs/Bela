//! The methods of `DDM` (`sympy/polys/matrices/ddm.py`), the dense format.

pub mod construction;

use super::dense::{self, Rows};
use super::{DMError, DMResult, DMat};
use crate::domain::{Coef, Dom};

impl DMat {
    /// `DDM._check(a, op, b, ashape, bshape)`.
    pub fn check(
        &self,
        op: &str,
        b: &DMat,
        ashape: (usize, usize),
        bshape: (usize, usize),
    ) -> DMResult<()> {
        if self.dom != b.dom {
            return Err(DMError::Domain(format!(
                "Domain mismatch: {} {op} {}",
                self.dom.name(),
                b.dom.name()
            )));
        }
        if ashape != bshape {
            return Err(DMError::Shape(format!(
                "Shape mismatch: {:?} {op} {:?}",
                self.shape(),
                b.shape()
            )));
        }
        Ok(())
    }

    pub fn convert_to(&self, k: &Dom) -> DMResult<DMat> {
        if *k == self.dom {
            return Ok(self.clone());
        }
        let a = self
            .a
            .iter()
            .map(|row| row.iter().map(|e| k.convert_from(e, &self.dom)).collect())
            .collect::<Result<Rows, _>>()?;
        Ok(DMat::new(a, self.rows, self.cols, k.clone()))
    }

    pub fn transpose(&self) -> DMat {
        let a = if self.rows > 0 {
            dense::transpose(&self.a, self.cols)
        } else {
            vec![vec![]; self.cols]
        };
        DMat::new(a, self.cols, self.rows, self.dom.clone())
    }

    pub fn add(&self, b: &DMat) -> DMResult<DMat> {
        self.check("+", b, self.shape(), b.shape())?;
        let mut c = self.clone();
        dense::iadd(&mut c.a, &b.a, &self.dom, false);
        Ok(c)
    }

    pub fn sub(&self, b: &DMat) -> DMResult<DMat> {
        self.check("-", b, self.shape(), b.shape())?;
        let mut c = self.clone();
        dense::iadd(&mut c.a, &b.a, &self.dom, true);
        Ok(c)
    }

    pub fn neg(&self) -> DMat {
        let mut c = self.clone();
        dense::ineg(&mut c.a, &self.dom);
        c
    }

    /// `a.mul(b)` (`a[i][j] * b`) or `a.rmul(b)` (`b * a[i][j]`).
    pub fn mul_scalar(&self, b: &Coef, right: bool) -> DMat {
        let mut c = self.clone();
        dense::imul(&mut c.a, b, &self.dom, right);
        c
    }

    pub fn matmul(&self, b: &DMat) -> DMResult<DMat> {
        self.check("*", b, (0, self.cols), (0, b.rows))?;
        let mut c = DMat::zeros(self.rows, b.cols, &self.dom);
        dense::imatmul(&mut c.a, &self.a, &b.a, &self.dom);
        Ok(c)
    }

    pub fn mul_elementwise(&self, b: &DMat) -> DMat {
        let k = &self.dom;
        let a = self
            .a
            .iter()
            .zip(&b.a)
            .map(|(ai, bi)| ai.iter().zip(bi).map(|(x, y)| k.mul(x, y)).collect())
            .collect();
        DMat::new(a, self.rows, self.cols, k.clone())
    }

    pub fn hstack(&self, others: &[DMat]) -> DMat {
        let mut a = self.a.clone();
        let mut cols = self.cols;
        for b in others {
            cols += b.cols;
            for (ai, bi) in a.iter_mut().zip(&b.a) {
                ai.extend(bi.iter().cloned());
            }
        }
        DMat::new(a, self.rows, cols, self.dom.clone())
    }

    pub fn vstack(&self, others: &[DMat]) -> DMat {
        let mut a = self.a.clone();
        let mut rows = self.rows;
        for b in others {
            rows += b.rows;
            a.extend(b.a.iter().cloned());
        }
        DMat::new(a, rows, self.cols, self.dom.clone())
    }

    pub fn nnz(&self) -> usize {
        self.a
            .iter()
            .map(|r| r.iter().filter(|e| !e.is_zero()).count())
            .sum()
    }

    pub fn extract(&self, rows: &[usize], cols: &[usize]) -> DMat {
        let a = rows
            .iter()
            .map(|&i| cols.iter().map(|&j| self.a[i][j].clone()).collect())
            .collect();
        DMat::new(a, rows.len(), cols.len(), self.dom.clone())
    }

    /// `DDM.rref()`: partial pivoting for real and complex floats.
    pub fn rref(&self) -> DMResult<(DMat, Vec<usize>)> {
        let mut b = self.clone();
        let pp = self.dom.is_float();
        let pivots = dense::irref(&mut b.a, &self.dom, pp)?;
        Ok((b, pivots))
    }

    pub fn rref_den(&self) -> DMResult<(DMat, Coef, Vec<usize>)> {
        let mut b = self.clone();
        let (den, pivots) = dense::irref_den(&mut b.a, &self.dom)?;
        Ok((b, den, pivots))
    }

    pub fn nullspace(&self) -> DMResult<(DMat, Vec<usize>)> {
        let (r, pivots) = self.rref()?;
        Ok(r.nullspace_from_rref(Some(&pivots)))
    }

    /// `DDM.nullspace_from_rref(pivots)`.
    pub fn nullspace_from_rref(&self, pivots: Option<&[usize]>) -> (DMat, Vec<usize>) {
        let (m, n) = self.shape();
        let k = &self.dom;
        let pivots: Vec<usize> = match pivots {
            Some(p) => p.to_vec(),
            None => {
                let mut p = vec![];
                let mut last: Option<usize> = None;
                for i in 0..m {
                    let start = last.map_or(0, |l| l + 1);
                    if let Some(j) = (start..n).find(|&j| !self.a[i][j].is_zero()) {
                        last = Some(j);
                        p.push(j);
                    }
                }
                p
            }
        };
        if pivots.is_empty() {
            return (DMat::eye(n, n, k), (0..n).collect());
        }
        let pivot_val = self.a[0][pivots[0]].clone();
        let mut basis = vec![];
        let mut nonpivots = vec![];
        for i in 0..n {
            if pivots.contains(&i) {
                continue;
            }
            nonpivots.push(i);
            let mut vec: Vec<Coef> = (0..n)
                .map(|j| if i == j { pivot_val.clone() } else { k.zero() })
                .collect();
            for (ii, &jj) in pivots.iter().enumerate() {
                vec[jj] = k.sub(&vec[jj], &self.a[ii][i]);
            }
            basis.push(vec);
        }
        let nb = basis.len();
        (DMat::new(basis, nb, n, k.clone()), nonpivots)
    }

    pub fn det(&self) -> DMResult<Coef> {
        if self.rows != self.cols {
            return Err(DMError::NonSquare(
                "Determinant of non-square matrix".into(),
            ));
        }
        let mut b = self.a.clone();
        dense::idet(&mut b, &self.dom)
    }

    pub fn inv(&self) -> DMResult<DMat> {
        if self.rows != self.cols {
            return Err(DMError::NonSquare(
                "Determinant of non-square matrix".into(),
            ));
        }
        let a = dense::iinv(&self.a, &self.dom)?;
        Ok(DMat::new(a, self.rows, self.cols, self.dom.clone()))
    }

    pub fn lu(&self) -> DMResult<super::Lu<DMat>> {
        let k = &self.dom;
        let mut u = self.clone();
        let mut l = DMat::eye(self.rows, self.rows, k);
        let swaps = dense::ilu_split(&mut l.a, &mut u.a, k)?;
        Ok((l, u, swaps))
    }

    pub fn lu_solve(&self, b: &DMat) -> DMResult<DMat> {
        self.check("lu_solve", b, (self.rows, 0), (b.rows, 0))?;
        if !self.dom.is_field() {
            return Err(DMError::Domain("lu_solve requires a field".into()));
        }
        let (l, u, swaps) = self.lu()?;
        let x = dense::ilu_solve(&l.a, &u.a, &swaps, &b.a, b.cols, &self.dom)?;
        Ok(DMat::new(x, self.cols, b.cols, self.dom.clone()))
    }

    pub fn charpoly(&self) -> DMResult<Vec<Coef>> {
        if self.rows != self.cols {
            return Err(DMError::NonSquare("Charpoly of non-square matrix".into()));
        }
        let v = dense::berk(&self.a, &self.dom)?;
        Ok(v.into_iter().map(|mut r| r.remove(0)).collect())
    }

    /// `DDM._fflu()`: the fraction-free LU decomposition and the row
    /// permutation.
    #[allow(clippy::needless_range_loop)]
    fn fflu_lu(&self) -> DMResult<(Rows, Vec<usize>)> {
        let (rows, cols) = self.shape();
        let k = &self.dom;
        let mut lu = self.a.clone();
        let mut perm: Vec<usize> = (0..rows).collect();
        let mut rank = 0;
        for j in 0..rows.min(cols) {
            if (0..rows).all(|i| lu[i][j].is_zero()) {
                continue;
            }
            let Some(pivot_row) = (rank..rows).find(|&i| !lu[i][j].is_zero()) else {
                continue;
            };
            if pivot_row != rank {
                lu.swap(rank, pivot_row);
                perm.swap(rank, pivot_row);
            }
            let pivot = lu[rank][j].clone();
            for i in rank + 1..rows {
                let multiplier = lu[i][j].clone();
                let denominator = if rank > 0 {
                    lu[rank - 1][rank - 1].clone()
                } else {
                    k.one()
                };
                for kk in j + 1..cols {
                    let v = k.sub(
                        &k.mul(&pivot, &lu[i][kk]),
                        &k.mul(&lu[rank][kk], &multiplier),
                    );
                    lu[i][kk] = k.exquo(&v, &denominator)?;
                }
                lu[i][j] = multiplier;
            }
            rank += 1;
        }
        Ok((lu, perm))
    }

    /// `DDM.fflu()`: `(P, L, D, U)`.
    #[allow(clippy::needless_range_loop)]
    pub fn fflu(&self) -> DMResult<(DMat, DMat, DMat, DMat)> {
        let (rows, cols) = self.shape();
        let k = &self.dom;
        let (mut u, perm) = self.fflu_lu()?;
        let mut p = DMat::zeros(rows, rows, k);
        for (i, &pi) in perm.iter().enumerate() {
            p.a[i][pi] = k.one();
        }
        let mut l = DMat::zeros(rows, rows, k);
        let (mut i, mut j) = (0, 0);
        while i < rows && j < cols {
            if !u[i][j].is_zero() {
                l.a[i][i] = u[i][j].clone();
                for ll in i + 1..rows {
                    l.a[ll][i] = u[ll][j].clone();
                    u[ll][j] = k.zero();
                }
                i += 1;
            }
            j += 1;
        }
        for ii in i..rows {
            l.a[ii][ii] = k.one();
        }
        let mut d = DMat::zeros(rows, rows, k);
        if rows >= 1 {
            d.a[0][0] = l.a[0][0].clone();
        }
        for ii in 1..rows {
            d.a[ii][ii] = k.mul(&l.a[ii - 1][ii - 1], &l.a[ii][ii]);
        }
        Ok((p, l, d, DMat::new(u, rows, cols, k.clone())))
    }

    /// `DDM.qr()`: Gram-Schmidt.
    pub fn qr(&self) -> DMResult<(DMat, DMat)> {
        let (rows, cols) = self.shape();
        let k = &self.dom;
        let mut q = self.a.clone();
        let mut r = DMat::zeros(rows.min(cols), cols, k);
        if !k.is_field() {
            return Err(DMError::Domain(
                "QR decomposition requires a field (e.g. QQ).".into(),
            ));
        }
        let dot = |q: &Rows, i: usize, j: usize| {
            let mut s = k.zero();
            for row in q.iter().take(rows) {
                s = k.add(&s, &k.mul(&row[i], &row[j]));
            }
            s
        };
        for j in 0..cols {
            for i in 0..j.min(rows) {
                let dot_ii = dot(&q, i, i);
                if !dot_ii.is_zero() {
                    r.a[i][j] = k.exquo(&dot(&q, i, j), &dot_ii)?;
                    for row in q.iter_mut().take(rows) {
                        row[j] = k.sub(&row[j], &k.mul(&r.a[i][j], &row[i]));
                    }
                }
            }
            if j < rows && !dot(&q, j, j).is_zero() {
                r.a[j][j] = k.one();
            }
        }
        let qm = DMat::new(q, rows, cols, k.clone());
        let qm = qm.extract(
            &(0..rows).collect::<Vec<_>>(),
            &(0..rows.min(cols)).collect::<Vec<_>>(),
        );
        Ok((qm, r))
    }

    pub fn is_zero_matrix(&self) -> bool {
        self.a.iter().all(|r| r.iter().all(Coef::is_zero))
    }

    pub fn is_upper(&self) -> bool {
        self.a
            .iter()
            .enumerate()
            .all(|(i, r)| r.iter().take(i).all(Coef::is_zero))
    }

    pub fn is_lower(&self) -> bool {
        self.a
            .iter()
            .enumerate()
            .all(|(i, r)| r.iter().skip(i + 1).all(Coef::is_zero))
    }

    pub fn diagonal(&self) -> Vec<Coef> {
        (0..self.rows.min(self.cols))
            .map(|i| self.a[i][i].clone())
            .collect()
    }
}
