//! Python's binary operators on expressions for algorithms that cannot
//! fail midway (the matrix algorithms, Markov chains, ...): an error is
//! deferred (`defer_error`) and the result is `nan`, so a public boundary
//! can raise the first error.

use super::*;

/// The operators of SymPy's `Expr` (`a + b` is `Add(a, b)`, except that
/// two numbers with a Float among them combine directly as `Float.__add__`
/// does).
impl Context {
    /// Bridge fallible Python operator dispatch into the matrix algorithms'
    /// unchecked expressions. Public boundaries preserve the first error.
    fn op_result(&self, value: crate::Result<Expr>) -> Expr {
        value.unwrap_or_else(|error| {
            crate::build::defer_error(error);
            self.nan()
        })
    }

    /// `a + b` (including reflected AccumBounds priority).
    pub fn op_add(&self, a: &Expr, b: &Expr) -> Expr {
        self.op_result(self.py_add(a, b))
    }

    /// `a - b`.
    pub fn op_sub(&self, a: &Expr, b: &Expr) -> Expr {
        self.op_result(self.py_sub(a, b))
    }

    /// `a * b`.
    pub fn op_mul(&self, a: &Expr, b: &Expr) -> Expr {
        self.op_result(self.py_mul(a, b))
    }

    /// `a / b`.
    pub fn op_div(&self, a: &Expr, b: &Expr) -> Expr {
        self.op_result(self.py_div(a, b))
    }

    /// Python's `sum(items)`: `((0 + a) + b) + ...`.
    pub fn op_sum(&self, items: impl IntoIterator<Item = Expr>) -> Expr {
        items
            .into_iter()
            .fold(self.zero(), |acc, x| self.op_add(&acc, &x))
    }
}
