//! The methods of `SDM` (`sympy/polys/matrices/sdm.py`), the sparse format.

use std::collections::BTreeMap;

use super::sparse::{self, Rows};
use super::{DMError, DMResult, SMat, SRow};
use crate::domain::{Coef, Dom};

impl SMat {
    pub fn convert_to(&self, k: &Dom) -> DMResult<SMat> {
        if *k == self.dom {
            return Ok(self.clone());
        }
        let k0 = self.dom.clone();
        let a = sparse::try_unop(&self.a, &|e| Ok(k.convert_from(e, &k0)?))?;
        Ok(SMat::new(a, self.rows, self.cols, k.clone()))
    }

    pub fn transpose(&self) -> SMat {
        SMat::new(
            sparse::transpose(&self.a),
            self.cols,
            self.rows,
            self.dom.clone(),
        )
    }

    fn like(&self, a: Rows) -> SMat {
        SMat::new(a, self.rows, self.cols, self.dom.clone())
    }

    pub fn add(&self, b: &SMat) -> SMat {
        let k = &self.dom;
        self.like(sparse::binop(
            &self.a,
            &b.a,
            &|x, y| k.add(x, y),
            &|x| x.clone(),
            &|y| y.clone(),
        ))
    }

    pub fn sub(&self, b: &SMat) -> SMat {
        let k = &self.dom;
        self.like(sparse::binop(
            &self.a,
            &b.a,
            &|x, y| k.sub(x, y),
            &|x| x.clone(),
            &|y| k.neg(y),
        ))
    }

    pub fn neg(&self) -> SMat {
        let k = &self.dom;
        self.like(sparse::unop(&self.a, &|x| k.neg(x)))
    }

    /// `A.mul(b)` (`a[i][j] * b`) or `A.rmul(b)` (`b * a[i][j]`).
    pub fn mul_scalar(&self, b: &Coef, right: bool) -> SMat {
        let k = &self.dom;
        let op = |x: &Coef| if right { k.mul(b, x) } else { k.mul(x, b) };
        let zero = k.zero();
        let zero_product = op(&zero);
        if k.is_exraw() && !zero_product.is_zero() {
            // Implicit zeros must be materialized when zero is not an
            // annihilator (infinities and NaN in EXRAW).
            let mut a = Rows::new();
            for i in 0..self.rows {
                let mut row = SRow::new();
                for j in 0..self.cols {
                    let value = self
                        .a
                        .get(&i)
                        .and_then(|r| r.get(&j))
                        .map_or_else(|| zero_product.clone(), op);
                    if !value.is_zero() {
                        row.insert(j, value);
                    }
                }
                if !row.is_empty() {
                    a.insert(i, row);
                }
            }
            self.like(a)
        } else {
            self.like(sparse::unop(&self.a, &op))
        }
    }

    pub fn mul_elementwise(&self, b: &SMat) -> DMResult<SMat> {
        if self.dom != b.dom {
            return Err(DMError::Domain(String::new()));
        }
        if self.shape() != b.shape() {
            return Err(DMError::Shape(String::new()));
        }
        let k = &self.dom;
        let z = k.zero();
        Ok(self.like(sparse::binop(
            &self.a,
            &b.a,
            &|x, y| k.mul(x, y),
            &|x| {
                if k.is_exraw() {
                    k.mul(x, &z)
                } else {
                    z.clone()
                }
            },
            &|y| {
                if k.is_exraw() {
                    k.mul(&z, y)
                } else {
                    z.clone()
                }
            },
        )))
    }

    pub fn matmul(&self, b: &SMat) -> DMResult<SMat> {
        if self.dom != b.dom {
            return Err(DMError::Domain(String::new()));
        }
        if self.cols != b.rows {
            return Err(DMError::Shape(String::new()));
        }
        let c = sparse::matmul(&self.a, &b.a, &self.dom, self.rows, b.cols);
        Ok(SMat::new(c, self.rows, b.cols, self.dom.clone()))
    }

    pub fn rref(&self) -> DMResult<(SMat, Vec<usize>)> {
        let (b, pivots, _) = sparse::irref(&self.a, &self.dom)?;
        Ok((self.like(b), pivots))
    }

    pub fn rref_den(&self) -> DMResult<(SMat, Coef, Vec<usize>)> {
        let (b, den, pivots) = sparse::rref_den(&self.a, &self.dom)?;
        Ok((self.like(b), den, pivots))
    }

    pub fn nullspace(&self) -> DMResult<(SMat, Vec<usize>)> {
        let ncols = self.cols;
        let k = &self.dom;
        let (b, pivots, nzcols) = sparse::irref(&self.a, k)?;
        let (basis, nonpivots) =
            sparse::nullspace_from_rref(&b, &k.one(), ncols, &pivots, &nzcols, k);
        let n = basis.len();
        let a: Rows = basis.into_iter().enumerate().collect();
        Ok((SMat::new(a, n, ncols, k.clone()), nonpivots))
    }

    /// `SDM.nullspace_from_rref(pivots)`.
    pub fn nullspace_from_rref(&self, pivots: Option<&[usize]>) -> (SMat, Vec<usize>) {
        let (_, n) = self.shape();
        let k = &self.dom;
        let pivots: Vec<usize> = match pivots {
            Some(p) => p.to_vec(),
            None => {
                let mut p: Vec<usize> = self
                    .a
                    .values()
                    .filter_map(|r| r.keys().next().copied())
                    .collect();
                p.sort_unstable();
                p
            }
        };
        if pivots.is_empty() {
            return (SMat::eye(n, n, k), (0..n).collect());
        } else if pivots.len() == n {
            return (SMat::zeros(0, n, k), vec![]);
        }
        let pivot_val = self.a[&0][&pivots[0]].clone();
        let mut nonzero_cols: BTreeMap<usize, Vec<(usize, Coef)>> = BTreeMap::new();
        for (&i, ai) in &self.a {
            for (&j, aij) in ai {
                nonzero_cols.entry(j).or_default().push((i, aij.clone()));
            }
        }
        let mut basis = vec![];
        let mut nonpivots = vec![];
        for j in 0..n {
            if pivots.contains(&j) {
                continue;
            }
            nonpivots.push(j);
            let mut vec = SRow::from([(j, pivot_val.clone())]);
            for (ip, aij) in nonzero_cols.get(&j).map(Vec::as_slice).unwrap_or_default() {
                vec.insert(pivots[*ip], k.neg(aij));
            }
            basis.push(vec);
        }
        let nb = basis.len();
        (
            SMat::new(basis.into_iter().enumerate().collect(), nb, n, k.clone()),
            nonpivots,
        )
    }

    pub fn particular(&self) -> DMResult<SMat> {
        let ncols = self.cols;
        let (b, pivots, _) = sparse::irref(&self.a, &self.dom)?;
        let p = sparse::particular_from_rref(&b, ncols, &pivots, &self.dom)?;
        let a = if p.is_empty() {
            Rows::new()
        } else {
            Rows::from([(0, p)])
        };
        Ok(SMat::new(a, 1, ncols - 1, self.dom.clone()))
    }

    pub fn hstack(&self, others: &[SMat]) -> SMat {
        let mut a = self.a.clone();
        let mut cols = self.cols;
        for b in others {
            for (&i, bi) in &b.a {
                let ai = a.entry(i).or_default();
                for (&j, x) in bi {
                    ai.insert(j + cols, x.clone());
                }
            }
            cols += b.cols;
        }
        SMat::new(a, self.rows, cols, self.dom.clone())
    }

    pub fn vstack(&self, others: &[SMat]) -> SMat {
        let mut a = self.a.clone();
        let mut rows = self.rows;
        for b in others {
            for (&i, bi) in &b.a {
                a.insert(i + rows, bi.clone());
            }
            rows += b.rows;
        }
        SMat::new(a, rows, self.cols, self.dom.clone())
    }

    pub fn charpoly(&self) -> Vec<Coef> {
        let k = &self.dom;
        let n = self.rows;
        let p = sparse::berk(&self.a, n, k);
        let mut out = vec![k.zero(); n + 1];
        for (i, c) in p {
            out[i] = c;
        }
        out
    }

    pub fn scc(&self) -> Vec<Vec<usize>> {
        sparse::scc(&self.a, self.rows)
    }

    pub fn extract(&self, rows: &[usize], cols: &[usize]) -> SMat {
        let mut a = Rows::new();
        for (i2, &i1) in rows.iter().enumerate() {
            if let Some(r1) = self.a.get(&i1) {
                let r2: SRow = cols
                    .iter()
                    .enumerate()
                    .filter_map(|(j2, j1)| r1.get(j1).map(|x| (j2, x.clone())))
                    .collect();
                if !r2.is_empty() {
                    a.insert(i2, r2);
                }
            }
        }
        SMat::new(a, rows.len(), cols.len(), self.dom.clone())
    }

    pub fn is_zero_matrix(&self) -> bool {
        self.a.is_empty()
    }

    pub fn is_upper(&self) -> bool {
        self.a.iter().all(|(&i, r)| r.keys().all(|&j| i <= j))
    }

    pub fn is_lower(&self) -> bool {
        self.a.iter().all(|(&i, r)| r.keys().all(|&j| i >= j))
    }

    pub fn diagonal(&self) -> Vec<Coef> {
        // As SymPy: one entry per nonzero row on the diagonal's span.
        let z = self.dom.zero();
        self.a
            .iter()
            .filter(|(i, _)| **i < self.cols)
            .map(|(i, r)| r.get(i).cloned().unwrap_or_else(|| z.clone()))
            .collect()
    }
}
