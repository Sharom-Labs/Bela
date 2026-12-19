//! Small helpers shared by the summation code and the kernel code next to
//! it (Gosper's algorithm, `hyperexpand`, the `evalf` of sums): the error
//! text of what isn't ported, and the structural tests SymPy writes inline.
//!
//! They lived in `summations`; they moved here so that the kernel does not
//! name the summation subsystem (`docs/design/core-architecture.md`).

use crate::error::Error;
use crate::expr::{Expr, Node, Special};

pub fn unsupported(m: &str) -> Error {
    Error::Unsupported(format!("summation: {m}"))
}

/// Whether `e` is (structurally) `nan`.
pub fn is_nan(e: &Expr) -> bool {
    matches!(e.node(), Node::Special(Special::NaN))
}

/// `bool(e)` for an expression: false only for a zero number and `false`.
pub fn truthy(e: &Expr) -> bool {
    match e.node() {
        Node::Number(n) => !n.is_zero(),
        Node::Special(Special::False) => false,
        _ => true,
    }
}

/// `e.has(x)`: structural containment (bound occurrences count).
pub use crate::traverse::has;
