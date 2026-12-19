//! Baseline-aware classical dyadic display (#28736).
//!
//! The host owns reference-frame vector objects; it supplies their pictures
//! and a scalar printer. Signs, coefficient grouping and layout stay native.

use crate::{Expr, Node};

use super::{Part, Pict};

pub struct DyadicPrettyTerm {
    pub coefficient: Expr,
    pub left: Pict,
    pub right: Pict,
}

/// Compose scalar blocks and vector bases before rendering any strings.
/// The scalar callback preserves the caller's printer settings and hooks.
pub fn dyadic_pretty<E>(
    terms: &[DyadicPrettyTerm],
    unicode: bool,
    mut print: impl FnMut(&Expr) -> Result<Pict, E>,
) -> Result<Pict, E> {
    let mut output: Option<Pict> = None;
    for term in terms {
        let c = &term.coefficient;
        let ctx = c.context();
        let negative = ctx.as_coeff_mul(c).0.is_negative();
        let positive = if negative { ctx.neg_(c) } else { c.clone() };
        let bar = if unicode { "⊗" } else { "|" };
        let unit = Pict::laid_atom(term.left.right(&[bar.into(), (&term.right).into()]));
        let picture = if positive.is_one() {
            unit
        } else {
            let mut coefficient = print(&positive)?;
            if matches!(positive.node(), Node::Add(_)) {
                coefficient = Pict::laid_atom(coefficient.parens());
            }
            Pict::laid_atom(coefficient.right(&[" ".into(), (&unit).into()]))
        };
        output = Some(match output {
            None => Pict::laid_atom(picture.left1(if negative { "- " } else { "" })),
            Some(previous) => Pict::laid_atom(previous.right(&[
                Part::from(if negative { " - " } else { " + " }),
                (&picture).into(),
            ])),
        });
    }
    Ok(output.unwrap_or_else(|| Pict::atom("0")))
}

#[cfg(test)]
#[path = "dyadic/tests.rs"]
mod tests;
