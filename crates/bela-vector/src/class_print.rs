//! Vector-owner pretty and LaTeX presentation.
use crate::vector_class::{class, index_of, sys_name, sys_names};
use crate::{Compound, Expr};
/// The name of a base vector (`vector`) or scalar within its system.
fn own_name(e: &Expr, vector: bool) -> (String, String) {
    let sys = &e.args()[1];
    let (vectors, variables) = sys_names(sys);
    let names = if vector { vectors } else { variables };
    (names[index_of(e)].to_string(), sys_name(sys).to_string())
}

/// `_pretty_form`: how the pretty printer shows a base vector, scalar or
/// dyadic, or a zero.
pub fn pretty_form(e: &Expr) -> Option<String> {
    Some(match class(e)? {
        Compound::BaseVector | Compound::BaseScalar => {
            let (n, s) = own_name(e, class(e) == Some(Compound::BaseVector));
            format!("{n}_{s}")
        }
        Compound::BaseDyadic => format!(
            "({}|{})",
            pretty_form(&e.args()[0])?,
            pretty_form(&e.args()[1])?
        ),
        Compound::VectorZero => "0".into(),
        Compound::DyadicZero => "(0|0)".into(),
        _ => return None,
    })
}

/// `_latex_form`: how the LaTeX printer shows a base vector, scalar or
/// dyadic, or a zero.
pub fn latex_form(e: &Expr) -> Option<String> {
    Some(match class(e)? {
        Compound::BaseVector => {
            let (n, s) = own_name(e, true);
            format!("\\mathbf{{\\hat{{{n}}}_{{{s}}}}}")
        }
        Compound::BaseScalar => {
            let (n, s) = own_name(e, false);
            format!("\\mathbf{{{{{n}}}_{{{s}}}}}")
        }
        Compound::BaseDyadic => format!(
            "\\left({}{{\\middle|}}{}\\right)",
            latex_form(&e.args()[0])?,
            latex_form(&e.args()[1])?
        ),
        Compound::VectorZero => "\\mathbf{\\hat{0}}".into(),
        Compound::DyadicZero => "(\\mathbf{\\hat{0}}|\\mathbf{\\hat{0}})".into(),
        _ => return None,
    })
}

/// `e.precedence` as the printers see it.
pub fn precedence(e: &Expr) -> u32 {
    crate::display::precedence(e)
}
