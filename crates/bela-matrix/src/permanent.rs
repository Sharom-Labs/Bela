//! `M.per()`, the permanent, by Ryser's formula (SymPy's `_per`).
#[allow(unused_imports)]
use crate::prelude::*;

use super::{MResult, Matrix};
use crate::build::simplify_settings::SimplifyOpts;
use crate::expr::Expr;
use crate::number::Integer;

/// `n choose k` (`nC`): 0 for `k > n`.
fn n_choose(n: usize, k: usize) -> Integer {
    if k > n {
        return Integer::ZERO;
    }
    let mut r = num_bigint::BigInt::from(1);
    for i in 0..k {
        r = r * (n - i) / (i + 1);
    }
    Integer::from_big(r)
}

/// The `k`-subsets of `0..n` in `itertools.combinations` order.
fn combinations(n: usize, k: usize) -> Vec<Vec<usize>> {
    let mut out = Vec::new();
    let mut idx: Vec<usize> = (0..k).collect();
    if k > n {
        return out;
    }
    loop {
        out.push(idx.clone());
        let Some(i) = (0..k).rev().find(|&i| idx[i] != i + n - k) else {
            return out;
        };
        idx[i] += 1;
        for j in i + 1..k {
            idx[j] = idx[j - 1] + 1;
        }
    }
}

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub trait PermanentContext {
    /// `M.per()`: the permanent of an `m x n` matrix (of the transpose if
    /// `m > n`), simplified.
    fn matrix_per(&self, m: &Matrix) -> MResult<Expr>;
}

impl PermanentContext for crate::Context {
    fn matrix_per(&self, m: &Matrix) -> MResult<Expr> {
        let t;
        let m = if m.rows > m.cols {
            t = m.transpose();
            &t
        } else {
            m
        };
        let (rows, n) = (m.rows, m.cols);
        let mut perm = self.zero();
        for k in 1..=rows {
            for subset in combinations(n, k) {
                let mut prod = self.one();
                for i in 0..rows {
                    let s = self.add_(subset.iter().map(|&j| m.get(i, j).clone()).collect());
                    prod = self.mul_(vec![prod, s]);
                }
                let sign = if k % 2 == 0 { 1 } else { -1 };
                let c = self.integer(n_choose(n - k, rows - k));
                perm = self.add_(vec![perm, self.mul_(vec![prod, self.int(sign), c])]);
            }
        }
        if rows % 2 == 1 {
            perm = self.neg_(&perm);
        }
        Ok(self.simplify(&perm, SimplifyOpts::default())?)
    }
}
