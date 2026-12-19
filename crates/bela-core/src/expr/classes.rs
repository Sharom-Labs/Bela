//! SymPy's class tests on native nodes that construction and parsing ask
//! (`is_Boolean`, `is_Relational`); the printers' own tests are in
//! `printing::latex::kinds`, which re-exports these.

use crate::expr::{Compound, Expr, Node};

/// The `BooleanFunction` classes.
pub fn is_logic_function(k: Compound) -> bool {
    matches!(
        k,
        Compound::And
            | Compound::Or
            | Compound::Not
            | Compound::Xor
            | Compound::Implies
            | Compound::Equivalent
            | Compound::Nand
            | Compound::Nor
            | Compound::Xnor
            | Compound::ITE
    )
}

/// `e.is_Boolean`: `true`, `false` and the logic functions.
pub fn is_boolean(e: &Expr) -> bool {
    match e.node() {
        Node::Special(s) => s.is_boolean(),
        Node::Compound(k, _) => is_logic_function(*k),
        _ => false,
    }
}

/// `e.is_Relational`.
pub fn is_relational(e: &Expr) -> bool {
    matches!(e.node(), Node::Compound(k, _) if k.is_relational())
}

/// `e.is_Atom`.
pub fn is_atom(e: &Expr) -> bool {
    match e.node() {
        Node::Number(_) | Node::Symbol(_) | Node::Special(_) | Node::Str(_) => true,
        Node::Opaque(c, _) => c.is_atom(),
        _ => false,
    }
}
