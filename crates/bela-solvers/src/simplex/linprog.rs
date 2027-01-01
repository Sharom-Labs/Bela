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
        if a.len() != b.len() || eq.is_some_and(|(ae, be)| ae.len() != be.len()) {
            return Err(Error::InvalidArgument(
                "constraint matrix and RHS must have the same number of rows".into(),
            ));
        }
        if a.iter()
            .chain(eq.into_iter().flat_map(|(ae, _)| ae))
            .any(|r| r.len() != cols)
        {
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
        let Some(bounds) = bounds else {
            let (value, point, _) = self.simplex(&a, &b, c, &self.zero(), false)?;
            return Ok((value, point));
        };
        if bounds.len() != cols {
            return Err(Error::InvalidArgument(
                "expected one bound per variable".into(),
            ));
        }
        if !bounds
            .iter()
            .flat_map(|(lo, hi)| lo.iter().chain(hi))
            .all(|v| v.as_number().is_some())
        {
            return Err(Error::Type(
                "\nOnly rationals and floats are allowed.".into(),
            ));
        }

        // Parametrize the original coordinate, rather than constraining it
        // as a nonnegative simplex variable. Depending on the bounds it is
        // lo + u, hi - u, or u - v, where u and v are nonnegative.
        let mut shifts = Vec::with_capacity(cols);
        let mut objective = c.to_vec();
        for (j, (lo, hi)) in bounds.iter().enumerate() {
            shifts.push(
                lo.as_ref()
                    .or(hi.as_ref())
                    .cloned()
                    .unwrap_or_else(|| self.zero()),
            );
            if lo.is_none() && hi.is_some() {
                objective[j] = self.neg(&objective[j])?;
            }
        }
        let free: Vec<_> = bounds
            .iter()
            .enumerate()
            .filter_map(|(j, (lo, hi))| (lo.is_none() && hi.is_none()).then_some(j))
            .collect();
        let dot_shift = |row: &[Expr]| {
            self.add(
                row.iter()
                    .zip(&shifts)
                    .map(|(a, b)| self.mul([a.clone(), b.clone()]))
                    .collect::<Result<Vec<_>>>()?,
            )
        };
        for (row, rhs) in a.iter_mut().zip(&mut b) {
            *rhs = self.sub(rhs, &dot_shift(row)?)?;
            for (v, (lo, hi)) in row.iter_mut().zip(bounds) {
                if lo.is_none() && hi.is_some() {
                    *v = self.neg(v)?;
                }
            }
            for &j in &free {
                row.push(self.neg(&row[j])?);
            }
        }
        for &j in &free {
            objective.push(self.neg(&objective[j])?);
        }
        for (j, (lo, hi)) in bounds.iter().enumerate() {
            if let (Some(lo), Some(hi)) = (lo, hi) {
                let mut row = vec![self.zero(); objective.len()];
                row[j] = self.one();
                a.push(row);
                b.push(self.sub(hi, lo)?);
            }
        }
        let (value, point, _) = self.simplex(&a, &b, &objective, &self.zero(), false)?;
        let mut original = point[..cols].to_vec();
        for (j, ((lo, hi), shift)) in bounds.iter().zip(&shifts).enumerate() {
            original[j] = if lo.is_none() && hi.is_some() {
                self.sub(shift, &original[j])?
            } else {
                self.add([shift.clone(), original[j].clone()])?
            };
        }
        for (k, &j) in free.iter().enumerate() {
            original[j] = self.sub(&original[j], &point[cols + k])?;
        }
        Ok((self.add([value, dot_shift(c)?])?, original))
    }
}
