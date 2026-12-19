//! Codegen-owned class table, token fields and standalone display.

pub mod classes;
mod family;
pub mod fields;
pub mod print;
pub use family::install;

pub use classes::CodegenClass;

use crate::expr::{Compound, Expr, Node};

/// The codegen class of `e`, if it is a codegen node.
///
/// `MatrixSolve`, a matrix expression, is a `Compound::Ext` node.
pub fn codegen_class(e: &Expr) -> Option<CodegenClass> {
    match e.node() {
        Node::Compound(Compound::Ext(h), _) => {
            let id = crate::ext::family(h.family).token_class(*h)?;
            (id.family == crate::ext::families::CODEGEN)
                .then(|| CodegenClass::ALL.get(id.index as usize).copied())
                .flatten()
        }
        _ => None,
    }
}

/// The text of a `String` (or the name of a `Str`).
pub fn text(e: &Expr) -> Option<&str> {
    match e.node() {
        Node::Compound(_, a) if codegen_class(e).is_some_and(CodegenClass::is_string) => {
            match a[0].node() {
                Node::Str(s) => Some(s),
                _ => None,
            }
        }
        Node::Str(s) => Some(s),
        _ => None,
    }
}

/// The value of field `name` of a codegen node.
pub fn field<'a>(e: &'a Expr, name: &str) -> Option<&'a Expr> {
    let c = codegen_class(e)?;
    let i = fields::field_index(c, name)?;
    e.args().get(i)
}

/// The name of a type, `str(type.name)`.
pub fn type_name(t: &Expr) -> Option<&str> {
    field(t, "name").and_then(text)
}
