//! General Function-node predicate shared by substitution and simplification.
use crate::expr::{Expr, Func, Node};

pub fn is_function(e: &Expr) -> bool {
    match e.node() {
        Node::Func(f, _) => !matches!(f, Func::Min | Func::Max),
        Node::Apply(..) => true,
        _ => false,
    }
}
