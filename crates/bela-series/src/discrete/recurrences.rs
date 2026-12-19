//! `sympy/discrete/recurrences.py`: `linrec`, the n-th term of a linear
//! recurrence with constant coefficients, by repeated squaring of
//! `x**n mod` the characteristic polynomial.
#[allow(unused_imports)]
use crate::prelude::*;

use crate::expr::Expr;

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub trait DiscreteRecurrencesContext {
    /// `linrec(coeffs, init, n)` for `init` already padded to the order
    /// of the recurrence.
    fn linrec(&self, c: &[Expr], b: &[Expr], n: usize) -> Expr;
}

impl DiscreteRecurrencesContext for crate::Context {
    fn linrec(&self, c: &[Expr], b: &[Expr], n: usize) -> Expr {
        if c.is_empty() {
            return self.zero();
        }
        if n < c.len() {
            return b[n].clone();
        }
        let coeffs = self.linrec_coeffs(c, n);
        let terms: Vec<Expr> = coeffs
            .iter()
            .zip(b)
            .map(|(u, v)| self.mul_(vec![u.clone(), v.clone()]))
            .collect();
        // sum(terms[:-1], terms[-1])
        let (last, rest) = terms.split_last().expect("nonempty");
        rest.iter()
            .fold(last.clone(), |acc, t| self.add_(vec![acc, t.clone()]))
    }
}
