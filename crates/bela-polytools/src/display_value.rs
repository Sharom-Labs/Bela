//! `_print_AlgebraicNumber` of the str, LaTeX and pretty printers: an
//! aliased number prints as `as_poly().as_expr()` (its polynomial in the
//! alias), any other as `as_expr()`.
#[allow(unused_imports)]
use crate::prelude::*;

use crate::expr::{Expr, Node};
use crate::numberfields::AlgBase;

/// The expression an `AlgebraicNumber` node prints as, or None for
/// another node (or one whose minimal polynomial can't be found).
pub fn algebraic_number_value(e: &Expr) -> Option<Expr> {
    let Node::Opaque(c, a) = e.node() else {
        return None;
    };
    if c.name() != "AlgebraicNumber" || a.len() < 2 {
        return None;
    }
    let ctx = e.context();
    let an = ctx
        .algnum_new(
            AlgBase::Expr(a[0].clone()),
            Some(a[1].args().to_vec()),
            a.get(2).cloned(),
        )
        .ok()?;
    Some(match &an.alias {
        Some(x) => ctx.nf_poly_expr(&an.rep, x),
        None => ctx.algnum_as_expr(&an, None),
    })
}
