//! Convergence acceleration of sequences: `richardson` and `shanks`
//! (`sympy/series/acceleration.py`).
//!
//! Ported from SymPy 1.14, Copyright (c) SymPy Development Team,
//! BSD-3-Clause.
#[allow(unused_imports)]
use crate::prelude::*;

use crate::error::Result;
use crate::expr::{Expr, Func};
use crate::number::Integer;

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub trait AccelerationContext {
    /// `richardson(A, k, n, N)`: the Richardson extrapolation of `A(k)`
    /// for `k -> oo` from the terms `n, ..., n + N` (0 for a negative `N`:
    /// SymPy's `range(0, N + 1)` is empty).
    fn richardson(&self, a: &Expr, k: &Expr, n: i64, big_n: i64) -> Result<Expr>;
    /// `shanks(A, k, n, m)`: the Shanks transformation of `A(k)`, applied
    /// `m` times to the terms `0, ..., n + m + 1`. Negative counts follow
    /// SymPy's Python ranges and indexing: no transformation for `m < 1`,
    /// and `table[n]` counts from the end for a negative `n`.
    fn shanks(&self, a: &Expr, k: &Expr, n: i64, m: i64) -> Result<Expr>;
}

impl AccelerationContext for crate::Context {
    fn richardson(&self, a: &Expr, k: &Expr, n: i64, big_n: i64) -> Result<Expr> {
        let Ok(big_n) = u32::try_from(big_n) else {
            if big_n < 0 {
                return Ok(self.int(0));
            }
            return Err(crate::Error::Overflow(
                "out of range integral type conversion attempted".into(),
            ));
        };
        let mut terms = Vec::with_capacity(big_n as usize + 1);
        let factorial = |m: u32| self.func_(Func::Factorial, vec![self.int(m as i64)]);
        for j in 0..=big_n {
            let at = self.doit(&self.subs(a, k, &self.int(n + j as i64))?)?;
            let power = self.integer(Integer::from(n + j as i64).pow(big_n));
            let sign = if (j + big_n) % 2 == 0 { 1 } else { -1 };
            let num = self.mul_(vec![at, power, self.int(sign)]);
            let den = self.mul_(vec![factorial(j), factorial(big_n - j)]);
            terms.push(self.div_(&num, &den));
        }
        Ok(self.add_(terms))
    }
    fn shanks(&self, a: &Expr, k: &Expr, n: i64, m: i64) -> Result<Expr> {
        let len = usize::try_from(n.saturating_add(m).saturating_add(2)).unwrap_or(0);
        let mut table = (0..len)
            .map(|j| self.doit(&self.subs(a, k, &self.int(j as i64))?))
            .collect::<Result<Vec<_>>>()?;
        let mut table2 = table.clone();
        let two = self.int(2);
        for i in 1..=m.max(0) as usize {
            for j in i..len.saturating_sub(1) {
                let (x, y, z) = (&table[j - 1], &table[j], &table[j + 1]);
                let num = self.sub_(&self.mul_(vec![z.clone(), x.clone()]), &self.pow_(y, &two));
                let den = self.add_(vec![
                    z.clone(),
                    x.clone(),
                    self.neg_(&self.mul_(vec![two.clone(), y.clone()])),
                ]);
                table2[j] = self.div_(&num, &den);
            }
            table = table2.clone();
        }
        let at = if n < 0 { len as i64 + n } else { n };
        match usize::try_from(at).ok().filter(|&at| at < len) {
            Some(at) => Ok(table.swap_remove(at)),
            None => Err(crate::Error::Index("list index out of range".into())),
        }
    }
}
