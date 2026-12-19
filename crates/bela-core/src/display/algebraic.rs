//! The algebraic-number display value is supplied by polynomial tools.
use crate::Expr;

pub fn algebraic_number_value(e: &Expr) -> Option<Expr> {
    crate::ext::polys::polys().algebraic_number_value(e)
}
