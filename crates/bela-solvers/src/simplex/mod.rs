//! `sympy/solvers/simplex.py`: linear programming by the simplex method
//! with Bland's rule (`_simplex`), the problem set up from relationals
//! (`lpmin`, `lpmax`, `_lp`), from matrices (`linprog`) and the dual pair
//! of a problem (`_primal_dual`).
#[allow(unused_imports)]
use crate::prelude::*;

pub mod linprog;
pub mod lp;
pub mod primal_dual;

use std::cmp::Ordering;

use crate::error::{Error, Result};
use crate::error_text::filldedent;
use crate::expr::{Expr, Node};
use crate::number::Number;

pub use primal_dual::PrimalDual;

/// A dense matrix as its rows.
pub type Mat = Vec<Vec<Expr>>;

/// A native value of `argmax` or `argmin_dual`, including exact zeros.
pub type LpValue = Expr;
pub type SimplexResult = (Expr, Vec<LpValue>, Vec<LpValue>);

/// `UnboundedLPError(msg)`.
pub fn unbounded(msg: &str) -> Error {
    Error::InvalidArgument(format!("UnboundedLPError: {msg}"))
}

/// `InfeasibleLPError(msg)`.
pub fn infeasible(msg: &str) -> Error {
    Error::InvalidArgument(format!("InfeasibleLPError: {msg}"))
}

fn num(e: &Expr) -> &Number {
    e.as_number().expect("a Rational or Float entry")
}

/// `a` compared with `b`, both numbers.
fn cmp(a: &Expr, b: &Expr) -> Ordering {
    num(a).cmp_value(num(b))
}

fn sign0(a: &Expr) -> Ordering {
    match num(a) {
        n if n.is_zero() => Ordering::Equal,
        n if n.is_negative() => Ordering::Less,
        _ => Ordering::Greater,
    }
}

/// A variable's label for Bland's rule: `(is_dual, index)`.
type Label = (bool, usize);

#[cfg(test)]
mod tests;

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub trait SimplexContext {
    /// `_simplex(A, B, C, D, dual)`.
    fn simplex(
        &self,
        a: &Mat,
        b: &[Expr],
        c: &[Expr],
        d: &Expr,
        dual: bool,
    ) -> Result<SimplexResult>;
}

impl SimplexContext for crate::Context {
    fn simplex(
        &self,
        a: &Mat,
        b: &[Expr],
        c: &[Expr],
        d: &Expr,
        dual: bool,
    ) -> Result<SimplexResult> {
        if dual {
            // `_simplex(-A.T, C.T, B.T, -D)`
            let rows = a.len();
            let cols = a.first().map_or(0, Vec::len);
            let at: Mat = (0..cols)
                .map(|j| (0..rows).map(|i| self.neg_(&a[i][j])).collect())
                .collect();
            let (o, dd, p) = self.simplex(&at, c, b, &self.neg_(d), false)?;
            return Ok((self.neg_(&o), dd, p));
        }
        let has_a = a.iter().any(|r| !r.is_empty());
        let mut m: Mat = if has_a && !b.is_empty() {
            let mut m: Mat = a
                .iter()
                .zip(b)
                .map(|(r, bi)| {
                    let mut r = r.clone();
                    r.push(bi.clone());
                    r
                })
                .collect();
            let mut last = c.to_vec();
            last.push(d.clone());
            m.push(last);
            m
        } else {
            if has_a || !b.is_empty() {
                return Err(Error::InvalidArgument("must give A and B".into()));
            }
            let mut last = c.to_vec();
            last.push(d.clone());
            vec![last]
        };
        let n = m[0].len() - 1;
        let rows = m.len() - 1;
        if !m.iter().flatten().all(|e| {
            matches!(
                e.node(),
                Node::Number(Number::Integer(_) | Number::Rational(_) | Number::Float(_))
            )
        }) {
            return Err(Error::Type(
                "\nOnly rationals and floats are allowed.".into(),
            ));
        }
        let mut x: Vec<Label> = (0..n).map(|j| (false, j)).collect();
        let mut y: Vec<Label> = (0..rows).map(|i| (true, i)).collect();
        // Phase 1: a feasible basic solution
        loop {
            let bcol: Vec<Expr> = (0..rows).map(|i| m[i][n].clone()).collect();
            if bcol.iter().all(|e| sign0(e) != Ordering::Less) {
                break;
            }
            let k = (0..rows)
                .find(|&k| sign0(&bcol[k]) == Ordering::Less)
                .unwrap();
            let piv_cols: Vec<usize> = (0..n)
                .filter(|&j| sign0(&m[k][j]) == Ordering::Less)
                .collect();
            if piv_cols.is_empty() {
                return Err(infeasible("\nThe constraint set is empty!"));
            }
            let c = *piv_cols.iter().min_by_key(|&&j| (x[j], j)).unwrap();
            let mut piv_rows: Vec<usize> = (0..rows)
                .filter(|&i| {
                    sign0(&m[i][c]) == Ordering::Greater && sign0(&bcol[i]) != Ordering::Less
                })
                .collect();
            piv_rows.push(k);
            let r = self.lp_choose_row(&m, &bcol, &piv_rows, c, &y)?;
            m = self.lp_pivot(&m, r, c)?;
            std::mem::swap(&mut x[c], &mut y[r]);
        }
        // Phase 2: the optimum
        loop {
            let piv_cols: Vec<usize> = (0..n)
                .filter(|&j| sign0(&m[rows][j]) == Ordering::Less)
                .collect();
            if piv_cols.is_empty() {
                break;
            }
            let c = *piv_cols.iter().min_by_key(|&&j| (x[j], j)).unwrap();
            let piv_rows: Vec<usize> = (0..rows)
                .filter(|&i| sign0(&m[i][c]) == Ordering::Greater)
                .collect();
            if piv_rows.is_empty() {
                return Err(unbounded(&filldedent(
                    "Objective function can assume arbitrarily large values!",
                )));
            }
            let bcol: Vec<Expr> = (0..rows).map(|i| m[i][n].clone()).collect();
            let r = self.lp_choose_row(&m, &bcol, &piv_rows, c, &y)?;
            m = self.lp_pivot(&m, r, c)?;
            std::mem::swap(&mut x[c], &mut y[r]);
        }
        // every variable is in exactly one of `x` and `y`
        let mut argmax: Vec<LpValue> = vec![self.zero(); n];
        let mut argmin_dual: Vec<LpValue> = vec![self.zero(); rows];
        for (i, &(v, k)) in x.iter().enumerate() {
            if v {
                argmin_dual[k] = m[rows][i].clone();
            }
        }
        for (i, &(v, k)) in y.iter().enumerate() {
            if !v {
                argmax[k] = m[i][n].clone();
            }
        }
        Ok((self.neg_(&m[rows][n]), argmax, argmin_dual))
    }
}

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub(crate) trait SimplexContextInternal {
    /// `_pivot(M, i, j)`.
    fn lp_pivot(&self, m: &Mat, i: usize, j: usize) -> Result<Mat>;
    /// `_choose_pivot_row(A, B, candidate_rows, pivot_col, Y)`.
    fn lp_choose_row(
        &self,
        a: &Mat,
        b: &[Expr],
        rows: &[usize],
        col: usize,
        y: &[Label],
    ) -> Result<usize>;
}

impl SimplexContextInternal for crate::Context {
    fn lp_pivot(&self, m: &Mat, i: usize, j: usize) -> Result<Mat> {
        let mij = &m[i][j];
        if mij.is_zero() {
            return Err(Error::ZeroDivision(
                "Tried to pivot about zero-valued entry.".into(),
            ));
        }
        let inv = self.div(&self.one(), mij)?;
        // `Mi / Mij`: the matrix times `1/Mij`
        let row: Vec<Expr> = m[i]
            .iter()
            .map(|e| self.mul([e.clone(), inv.clone()]))
            .collect::<Result<_>>()?;
        let mut a: Mat = Vec::with_capacity(m.len());
        for r in m {
            let mut out = Vec::with_capacity(r.len());
            for (s, e) in r.iter().enumerate() {
                let t = self.mul([r[j].clone(), row[s].clone()])?;
                out.push(self.sub(e, &t)?);
            }
            a.push(out);
        }
        a[i] = row;
        for (r, out) in a.iter_mut().enumerate() {
            let neg = self.neg_(&m[r][j]);
            out[j] = self.mul([neg, inv.clone()])?;
        }
        a[i][j] = inv;
        Ok(a)
    }
    fn lp_choose_row(
        &self,
        a: &Mat,
        b: &[Expr],
        rows: &[usize],
        col: usize,
        y: &[Label],
    ) -> Result<usize> {
        let mut best: Option<(Expr, Label, usize)> = None;
        for &i in rows {
            let ratio = self.div(&b[i], &a[i][col])?;
            let better = match &best {
                None => true,
                Some((r, l, _)) => match cmp(&ratio, r) {
                    Ordering::Less => true,
                    Ordering::Equal => y[i] < *l,
                    Ordering::Greater => false,
                },
            };
            if better {
                best = Some((ratio, y[i], i));
            }
        }
        Ok(best.expect("a candidate row").2)
    }
}
