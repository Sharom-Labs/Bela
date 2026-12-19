//! Structural guards shared by factorial rules and simplification.
use crate::expr::{Expr, Func, Node, Special};

fn nonfinite_arithmetic(e: &Expr) -> bool {
    match e.node() {
        Node::Special(
            Special::Infinity | Special::NegativeInfinity | Special::ComplexInfinity | Special::NaN,
        ) => true,
        Node::Add(_) | Node::Mul(_) | Node::Pow(_) => e.args().iter().any(nonfinite_arithmetic),
        _ => false,
    }
}

pub fn nonfinite_factorial_args(f: Func, args: &[Expr]) -> bool {
    matches!(f, Func::RisingFactorial | Func::FallingFactorial)
        && args.first().is_some_and(nonfinite_arithmetic)
}

pub fn has_nonfinite_factorial(e: &Expr) -> bool {
    matches!(e.node(), Node::Func(f, args) if nonfinite_factorial_args(*f, args))
        || e.args().iter().any(has_nonfinite_factorial)
}
