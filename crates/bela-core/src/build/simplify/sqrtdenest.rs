//! Structural square-root predicates used by the kernel.
use crate::expr::{Expr, Node, Special};
use crate::number::{Integer, Number};

pub fn is_atom(e: &Expr) -> bool {
    matches!(
        e.node(),
        Node::Number(_) | Node::Symbol(_) | Node::Special(_)
    )
}

pub fn is_rational(e: &Expr) -> bool {
    matches!(
        e.as_number(),
        Some(Number::Integer(_) | Number::Rational(_))
    )
}

pub fn is_integer_number(e: &Expr) -> bool {
    matches!(e.as_number(), Some(Number::Integer(_)))
}

/// `is_sqrt(expr)`: a power with exponent `1/2` or `-1/2`.
pub fn is_sqrt(e: &Expr) -> bool {
    let Node::Pow([_, x]) = e.node() else {
        return false;
    };
    match x.as_number() {
        Some(Number::Rational(r)) => {
            *r.denom() == Integer::from(2)
                && (*r.numer() == Integer::from(1) || *r.numer() == Integer::from(-1))
        }
        _ => false,
    }
}

/// `sqrt_depth(p)`.
pub fn sqrt_depth(p: &Expr) -> i64 {
    if matches!(p.node(), Node::Special(Special::ImaginaryUnit)) {
        return 1;
    }
    if is_atom(p) {
        return 0;
    }
    if matches!(p.node(), Node::Add(_) | Node::Mul(_)) {
        return p.args().iter().map(sqrt_depth).max().unwrap_or(0);
    }
    if is_sqrt(p) {
        return sqrt_depth(&p.args()[0]) + 1;
    }
    0
}

/// `is_algebraic(p)`.
pub fn is_algebraic(p: &Expr) -> bool {
    if is_rational(p) {
        return true;
    }
    if is_atom(p) {
        return false;
    }
    if is_sqrt(p) || matches!(p.node(), Node::Pow([_, x]) if is_integer_number(x)) {
        return is_algebraic(&p.args()[0]);
    }
    if matches!(p.node(), Node::Add(_) | Node::Mul(_)) {
        return p.args().iter().all(is_algebraic);
    }
    false
}

impl crate::Context {
    pub fn sqrtdenest(&self, e: &Expr, max_iter: usize) -> crate::Result<Expr> {
        crate::ext::polys::polys().sqrtdenest(self, e, max_iter)
    }

    pub fn sqrt_match(&self, e: &Expr) -> crate::Result<Vec<Expr>> {
        crate::ext::polys::polys().sqrt_match(self, e)
    }

    pub fn sqrt_numeric_denest(&self, a: &Expr, b: &Expr, r: &Expr, d2: &Expr) -> Option<Expr> {
        crate::ext::polys::polys().sqrt_numeric_denest(self, a, b, r, d2)
    }

    pub fn sqrt_biquadratic_denest(
        &self,
        e: &Expr,
        a: &Expr,
        b: &Expr,
        r: &Expr,
        d2: &Expr,
    ) -> crate::Result<Option<Expr>> {
        crate::ext::polys::polys().sqrt_biquadratic_denest(self, e, a, b, r, d2)
    }
}
