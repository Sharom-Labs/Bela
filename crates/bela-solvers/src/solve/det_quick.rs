//! `det_perm`, `det_minor`, `det_quick` and `inv_quick` from
//! `sympy/solvers/solvers.py`: determinants and inverses of symbolic
//! matrices without the simplification of `Matrix.det`.
#[allow(unused_imports)]
use crate::prelude::*;

use crate::build::numeric_construction::is_number_class;
use crate::error::{Error, Result};
use crate::expr::{Expr, Node};
use crate::util::has_where;

/// A square matrix as its rows.
pub type Rows = Vec<Vec<Expr>>;

/// `generate_bell(n)`: the permutations of `range(n)` with each one a
/// single swap of neighbours from the previous one.
pub fn generate_bell(n: usize) -> Vec<Vec<usize>> {
    match n {
        0 => vec![],
        1 => vec![vec![0]],
        2 => vec![vec![0, 1], vec![1, 0]],
        3 => vec![
            vec![0, 1, 2],
            vec![0, 2, 1],
            vec![2, 0, 1],
            vec![2, 1, 0],
            vec![1, 2, 0],
            vec![1, 0, 2],
        ],
        _ => {
            let m = n - 1;
            let mut op: Vec<i64> = std::iter::once(0)
                .chain(std::iter::repeat_n(-1, m))
                .collect();
            let mut l: Vec<usize> = (0..n).collect();
            let mut out = vec![];
            loop {
                out.push(l.clone());
                let mut big: Option<usize> = None;
                let mut bigv: i64 = -1;
                for i in 0..n {
                    if op[i] != 0 && l[i] as i64 > bigv {
                        big = Some(i);
                        bigv = l[i] as i64;
                    }
                }
                let Some(i) = big else { break };
                let j = (i as i64 + op[i]) as usize;
                l.swap(i, j);
                op.swap(i, j);
                if j == 0 || j == m || l[(j as i64 + op[j]) as usize] > l[j] {
                    op[j] = 0;
                }
                for i in 0..j {
                    if l[i] > l[j] {
                        op[i] = 1;
                    }
                }
                for i in j + 1..n {
                    if l[i] > l[j] {
                        op[i] = -1;
                    }
                }
            }
            out
        }
    }
}

fn has_symbol(e: &Expr) -> bool {
    has_where(e, |s| matches!(s.node(), Node::Symbol(_)))
}

fn minor_submatrix(m: &Rows, i: usize, j: usize) -> Rows {
    m.iter()
        .enumerate()
        .filter(|(r, _)| *r != i)
        .map(|(_, row)| {
            row.iter()
                .enumerate()
                .filter(|(c, _)| *c != j)
                .map(|(_, e)| e.clone())
                .collect()
        })
        .collect()
}

/// `M[i, j]`, failing as SymPy's `a2idx` does past the shape.
fn at(m: &Rows, i: usize, j: usize) -> Result<Expr> {
    let row = m
        .get(i)
        .ok_or_else(|| Error::Index(format!("Index out of range: a[{i}]")))?;
    row.get(j)
        .cloned()
        .ok_or_else(|| Error::Index(format!("Index out of range: a[{j}]")))
}

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub trait SolveDetQuickContext {
    /// `det_perm(M)`: the determinant as the signed sum over the
    /// permutations, in `generate_bell` order.
    fn det_perm(&self, m: &Rows) -> Result<Expr>;
    /// `det_minor(M)`: the Laplace expansion along the first row.
    fn det_minor(&self, m: &Rows) -> Result<Expr>;
    /// `det_quick(M)`: `det_perm` or `det_minor` for a symbolic matrix,
    /// `None` when SymPy uses `M.det()`.
    fn det_quick(&self, m: &Rows) -> Result<Option<Expr>>;
    /// `inv_quick(M)`: the inverse by cofactors, `None` when SymPy uses
    /// `M.inv()`.
    fn inv_quick(&self, m: &Rows) -> Result<Option<Rows>>;
}

impl SolveDetQuickContext for crate::Context {
    fn det_perm(&self, m: &Rows) -> Result<Expr> {
        let n = m.len();
        let flat: Vec<&Expr> = m.iter().flatten().collect();
        let mut args = vec![];
        let mut s = true;
        for perm in generate_bell(n) {
            let mut fac = vec![];
            let mut idx = 0;
            for j in perm {
                // `list_[idx + j]` of a non-square matrix's entries.
                let e = flat
                    .get(idx + j)
                    .ok_or_else(|| Error::Index("list index out of range".into()))?;
                fac.push((*e).clone());
                idx += n;
            }
            let term = self.mul(fac)?;
            args.push(if s { term } else { self.neg_(&term) });
            s = !s;
        }
        self.add(args)
    }
    fn det_minor(&self, m: &Rows) -> Result<Expr> {
        let n = m.len();
        if n == 2 {
            let a = self.mul([at(m, 0, 0)?, at(m, 1, 1)?])?;
            let b = self.mul([at(m, 1, 0)?, at(m, 0, 1)?])?;
            return self.sub(&a, &b);
        }
        let mut total = self.zero();
        for i in 0..n {
            let m0i = at(m, 0, i)?;
            let term = if m0i.is_zero() {
                self.zero()
            } else {
                let d = self.det_minor(&minor_submatrix(m, 0, i))?;
                let parts = self
                    .make_add_args(&d)
                    .into_iter()
                    .map(|t| self.mul([m0i.clone(), t]))
                    .collect::<Result<Vec<_>>>()?;
                let sign = self.integer(if i % 2 == 0 { 1 } else { -1 });
                self.mul([sign, self.add(parts)?])?
            };
            total = self.add([total, term])?;
        }
        Ok(total)
    }
    fn det_quick(&self, m: &Rows) -> Result<Option<Expr>> {
        let entries: Vec<&Expr> = m.iter().flatten().collect();
        if entries.iter().any(|e| has_symbol(e)) {
            if m.len() < 8 && entries.iter().all(|e| has_symbol(e)) {
                return self.det_perm(m).map(Some);
            }
            return self.det_minor(m).map(Some);
        }
        Ok(None)
    }
    fn inv_quick(&self, m: &Rows) -> Result<Option<Rows>> {
        let entries: Vec<&Expr> = m.iter().flatten().collect();
        if entries.iter().all(|e| is_number_class(e)) {
            return Ok(None);
        }
        let perm = !entries.iter().any(|e| is_number_class(e));
        let det = |a: &Rows| {
            if perm {
                self.det_perm(a)
            } else {
                self.det_minor(a)
            }
        };
        let n = m.len();
        let d = det(m)?;
        if d.is_zero() {
            return Err(Error::NonInvertible(
                "Matrix det == 0; not invertible".into(),
            ));
        }
        let mut ret = vec![vec![self.zero(); n]; n];
        let mut s1: i64 = -1;
        for (i, _) in m.iter().enumerate() {
            s1 = -s1;
            let mut s = s1;
            for (j, row) in ret.iter_mut().enumerate() {
                let di = det(&minor_submatrix(m, i, j))?;
                row[i] = self.div(&self.mul([self.integer(s), di])?, &d)?;
                s = -s;
            }
        }
        Ok(Some(ret))
    }
}
