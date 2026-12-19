//! `SeqBase.find_linear_recurrence`: the shortest linear recurrence the
//! first terms of a sequence satisfy, and its generating function.
#[allow(unused_imports)]
use crate::prelude::*;

use crate::build::simplify_settings::SimplifyOpts;
use crate::error::Result;
use crate::expr::Expr;
use crate::matrix_data::{DetMethod, Matrix};

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub trait SequencesRecurrenceContext {
    /// `seq.find_linear_recurrence(n, d, gfvar)`: the coefficients, and
    /// with `gfvar` the generating function in it (`None` when there is
    /// no recurrence).
    fn seq_find_linear_recurrence(
        &self,
        seq: &Expr,
        n: i64,
        d: Option<usize>,
        gfvar: Option<&Expr>,
    ) -> Result<(Vec<Expr>, Option<Expr>)>;
}

impl SequencesRecurrenceContext for crate::Context {
    fn seq_find_linear_recurrence(
        &self,
        seq: &Expr,
        n: i64,
        d: Option<usize>,
        gfvar: Option<&Expr>,
    ) -> Result<(Vec<Expr>, Option<Expr>)> {
        let simp = |e: &Expr| self.simplify(e, SimplifyOpts::default());
        let x = self
            .seq_slice(seq, None, Some(n), None)?
            .iter()
            .map(|t| simp(&self.expand(t)?))
            .collect::<Result<Vec<_>>>()?;
        let lx = x.len();
        let r = match d {
            None => lx / 2,
            Some(d) => d.min(lx / 2),
        };
        let mut coeffs: Vec<Expr> = vec![];
        let rows = |from: usize, to: usize, l: usize| {
            let data: Vec<Expr> = (from..to)
                .flat_map(|k| x[k..k + l].iter().cloned())
                .collect();
            Matrix::new(to - from, l, data)
        };
        for l in 1..=r {
            let l2 = 2 * l;
            let m = rows(0, l, l);
            if crate::matrix_algorithms::algorithms()
                .det(self, &m, DetMethod::Bareiss)?
                .is_zero()
            {
                continue;
            }
            let rhs = Matrix::new(l, 1, x[l..l2].to_vec());
            let y = crate::matrix_algorithms::algorithms().lu_solve(self, &m, &rhs)?;
            let y = Matrix::new(
                y.rows,
                y.cols,
                y.data.iter().map(simp).collect::<Result<Vec<_>>>()?,
            );
            let reversed = || y.data.iter().rev().cloned().collect::<Vec<_>>();
            if lx == l2 {
                coeffs = reversed();
                break;
            }
            let m = rows(l, lx - l, l);
            let prod = self.matrix_mul(&m, &y);
            if prod.data[..] == x[l2..] {
                coeffs = reversed();
                break;
            }
        }
        let Some(g) = gfvar else {
            return Ok((coeffs, None));
        };
        let l = coeffs.len();
        if l == 0 {
            return Ok((vec![], None));
        }
        let gpow = |k: usize| self.pow_(g, &self.int(k as i64));
        let mut num = self.mul_(vec![x[l - 1].clone(), gpow(l - 1)]);
        let mut den = self.sub_(
            &self.one(),
            &self.mul_(vec![coeffs[l - 1].clone(), gpow(l)]),
        );
        for i in 0..l - 1 {
            num = self.add_(vec![num, self.mul_(vec![x[i].clone(), gpow(i)])]);
            for (j, xj) in x.iter().enumerate().take(l - i - 1) {
                let t = self.mul_(vec![coeffs[i].clone(), xj.clone(), gpow(i + j + 1)]);
                num = self.sub_(&num, &t);
            }
            den = self.sub_(&den, &self.mul_(vec![coeffs[i].clone(), gpow(i + 1)]));
        }
        let gf = self.div_(&self.factor(&num, &[])?, &self.factor(&den, &[])?);
        Ok((coeffs, Some(simp(&gf)?)))
    }
}
