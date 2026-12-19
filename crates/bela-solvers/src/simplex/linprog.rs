//! `linprog(c, A, b, A_eq, b_eq, bounds)`: minimize `c*x` subject to
//! `A*x <= b`, `A_eq*x == b_eq` and the bounds (`_handle_bounds`).
#[allow(unused_imports)]
use crate::prelude::*;

use super::{LpValue, Mat};
use crate::error::{Error, Result};
use crate::expr::Expr;

/// A variable's `(lower, upper)` bound, `None` for no bound.
pub type Bound = (Option<Expr>, Option<Expr>);

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub trait SimplexLinprogContext {
    /// `linprog(c, A, b, A_eq, b_eq, bounds)` with `c` a row, `a`/`b`
    /// the inequality rows (empty for none), `eq` the equality rows and
    /// `bounds` one per variable (`None` for the default `(0, None)`).
    fn linprog(
        &self,
        c: &[Expr],
        a: &Mat,
        b: &[Expr],
        eq: Option<(&Mat, &[Expr])>,
        bounds: Option<&[Bound]>,
    ) -> Result<(Expr, Vec<LpValue>)>;
}

impl SimplexLinprogContext for crate::Context {
    fn linprog(
        &self,
        c: &[Expr],
        a: &Mat,
        b: &[Expr],
        eq: Option<(&Mat, &[Expr])>,
        bounds: Option<&[Bound]>,
    ) -> Result<(Expr, Vec<LpValue>)> {
        let cols = c.len();
        let mut a: Mat = a.clone();
        let mut b: Vec<Expr> = b.to_vec();
        if a.iter().any(|r| r.len() != cols) {
            return Err(Error::InvalidArgument(
                "number of columns in A and C must match".into(),
            ));
        }
        if let Some((ae, be)) = eq {
            a.extend(ae.iter().cloned());
            a.extend(ae.iter().map(|r| r.iter().map(|e| self.neg_(e)).collect()));
            b.extend(be.iter().cloned());
            b.extend(be.iter().map(|e| self.neg_(e)));
        }
        let mut c = c.to_vec();
        let aux = match bounds {
            Some(bounds) => {
                let (a_, b_) = self.handle_bounds(bounds)?;
                let aux = a_.first().map_or(cols, Vec::len).saturating_sub(cols);
                if !a.is_empty() {
                    for r in a.iter_mut() {
                        r.resize(cols + aux, self.zero());
                    }
                    a.extend(a_);
                    b.extend(b_);
                } else {
                    a = a_;
                    b = b_;
                }
                c.resize(cols + aux, self.zero());
                aux
            }
            None => 0,
        };
        let (o, p, _) = self.simplex(&a, &b, &c, &self.zero(), false)?;
        let keep = p.len() - aux;
        Ok((o, p[..keep].to_vec()))
    }
}

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub(crate) trait SimplexLinprogContextInternal {
    /// `_handle_bounds(bounds)`: the rows of the bound constraints (with
    /// their auxiliary columns) and their right-hand sides.
    fn handle_bounds(&self, bounds: &[Bound]) -> Result<(Mat, Vec<Expr>)>;
}

impl SimplexLinprogContextInternal for crate::Context {
    fn handle_bounds(&self, bounds: &[Bound]) -> Result<(Mat, Vec<Expr>)> {
        let make = |len: usize, pairs: &[(isize, i64)]| -> Vec<Expr> {
            let mut li = vec![self.zero(); len];
            for &(idx, val) in pairs {
                let i = if idx < 0 {
                    (len as isize + idx) as usize
                } else {
                    idx as usize
                };
                li[i] = self.integer(val);
            }
            li
        };
        let mut unbound = vec![];
        let mut row: Vec<Vec<Expr>> = vec![];
        let mut row2: Vec<Expr> = vec![];
        let mut b_len = bounds.len();
        for (x, (a, b)) in bounds.iter().enumerate() {
            let x = x as isize;
            match (a, b) {
                (None, None) => unbound.push(x),
                (None, Some(b)) => {
                    b_len += 1;
                    row.push(make(b_len, &[(x, 1), (-1, 1)]));
                    row.push(make(b_len, &[(x, -1), (-1, -1)]));
                    row2.extend([b.clone(), self.neg_(b)]);
                }
                (Some(a), None) => {
                    if !a.is_zero() {
                        b_len += 1;
                        row.push(make(b_len, &[(x, 1), (-1, -1)]));
                        row.push(make(b_len, &[(x, -1), (-1, 1)]));
                        row2.extend([a.clone(), self.neg_(a)]);
                    }
                }
                (Some(a), Some(b)) => {
                    b_len += 1;
                    row.push(make(b_len, &[(x, 1), (-1, -1)]));
                    row.push(make(b_len, &[(x, -1), (-1, 1)]));
                    row.push(make(b_len, &[(-1, 1)]));
                    row2.extend([a.clone(), self.neg_(a), self.sub(b, a)?]);
                }
            }
        }
        for x in unbound {
            b_len += 2;
            row.push(make(b_len, &[(x, 1), (-1, 1), (-2, -1)]));
            row.push(make(b_len, &[(x, -1), (-1, -1), (-2, 1)]));
            row2.extend([self.zero(), self.zero()]);
        }
        let m = row
            .into_iter()
            .map(|mut r| {
                r.resize(b_len, self.zero());
                r
            })
            .collect();
        Ok((m, row2))
    }
}
