//! Kernel-owned input items for inequality services.
//!
//! Copyright (c) SymPy Development Team, BSD-3-Clause (ported code).

use crate::Expr;

/// An item of `reduce_rational_inequalities`: a relational or expression,
/// or an `(expr, rel)` pair.
#[derive(Clone, Debug)]
pub enum RatItem {
    Expr(Expr),
    Pair(Expr, String),
}
