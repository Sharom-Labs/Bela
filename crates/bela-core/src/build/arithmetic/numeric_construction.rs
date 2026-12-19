//! Ordinary numeric class readers and exact expression constructors.
use crate::expr::{Context, Expr, Node, Special};
use crate::number::{Integer, Number};
use num_bigint::BigInt;
use num_rational::BigRational;

pub fn int_of(e: &Expr) -> Option<&Integer> {
    match e.as_number() {
        Some(Number::Integer(i)) => Some(i),
        _ => None,
    }
}

pub fn is_number_class(e: &Expr) -> bool {
    match e.node() {
        Node::Number(_) => true,
        Node::Special(s) => matches!(
            s,
            Special::NaN | Special::Infinity | Special::NegativeInfinity
        ),
        _ => false,
    }
}

impl Context {
    pub fn big(&self, b: BigInt) -> Expr {
        self.number(Number::Integer(Integer::from_big(b)))
    }

    pub fn number_rat(&self, r: BigRational) -> Expr {
        self.number(Number::from_big_rational(r))
    }
}

// Shared exact-integer grouping; no expression or subsystem algorithm.
impl Context {
    pub fn split_gcd(a: &[Integer]) -> (Integer, Vec<Integer>, Vec<Integer>) {
        let mut g = a[0].clone();
        let mut b1 = vec![g.clone()];
        let mut b2 = vec![];
        for x in &a[1..] {
            let g1 = g.gcd(x);
            if g1.is_one() {
                b2.push(x.clone());
            } else {
                g = g1;
                b1.push(x.clone());
            }
        }
        (g, b1, b2)
    }
}
