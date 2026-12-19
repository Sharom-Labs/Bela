//! `type(a)` as Python prints it for the core classes (moved down from
//! polys, whose coercion errors and `AccumBounds` comparisons use it).

use crate::expr::{Expr, Node};

/// `type(a)` as Python prints it, for the core classes (`<class
/// 'sympy.core.mul.Mul'>`).
pub fn class_type_repr(a: &Expr) -> String {
    let name = crate::order::class_name(a);
    let module = match a.node() {
        Node::Add(_) => "sympy.core.add",
        Node::Mul(_) => "sympy.core.mul",
        Node::Pow(_) => "sympy.core.power",
        Node::Symbol(_) => "sympy.core.symbol",
        Node::Number(_) | Node::Special(_) => "sympy.core.numbers",
        Node::Func(..) | Node::Apply(..) => return name.to_string(),
        _ => return format!("<class '{name}'>"),
    };
    format!("<class '{module}.{name}'>")
}
