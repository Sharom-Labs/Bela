//! Numeric keys at the public boundary, separate from structural hashes
//! used to intern expressions and replay the dialect's internal ordering.

use bela_core::python_hash::numeric_hash;
use bela_core::{Expr, Integer, Node, Number, Special};

const INF: i64 = 314159; // Python sys.hash_info.inf
const IMAG: i64 = 1000003; // Python sys.hash_info.imag
static ZERO: Number = Number::Integer(Integer::ZERO);
static ONE: Number = Number::Integer(Integer::ONE);

#[derive(Clone, Copy)]
enum Real<'a> {
    Finite(&'a Number),
    Infinity(bool), // negative
}

impl Real<'_> {
    fn equal(self, other: Self) -> bool {
        match (self, other) {
            (Self::Finite(a), Self::Finite(b)) => a == b || a.cmp_value(b).is_eq(),
            (Self::Infinity(a), Self::Infinity(b)) => a == b,
            _ => false,
        }
    }

    fn hash(self) -> i64 {
        match self {
            Self::Infinity(negative) => {
                if negative {
                    -INF
                } else {
                    INF
                }
            }
            Self::Finite(n) => {
                let h = numeric_hash(n) as i64;
                // The modulus can divide both halves of a deliberately
                // unreduced dialect Rational. Reduce before taking the
                // exceptional denominator hash in that rare case.
                if h.unsigned_abs() == INF as u64
                    && let Number::Rational(r) = n
                {
                    let reduced = Number::rational(r.numer().clone(), r.denom().clone())
                        .expect("a rational has a nonzero denominator");
                    return numeric_hash(&reduced) as i64;
                }
                h
            }
        }
    }
}

fn is_i(value: &Expr) -> bool {
    matches!(value.node(), Node::Special(Special::ImaginaryUnit))
}

fn imaginary(value: &Expr) -> Option<&Number> {
    match value.node() {
        Node::Special(Special::ImaginaryUnit) => Some(&ONE),
        Node::Mul(terms) => match terms.as_ref() {
            [i, n] if is_i(i) => n.as_number(),
            [n, i] if is_i(i) => n.as_number(),
            _ => None,
        },
        _ => None,
    }
}

/// Only explicit numerical atoms and rectangular numeric expressions have
/// numeric keys. Do not evaluate any symbolic expression while hashing it.
fn parts(value: &Expr) -> Option<(Real<'_>, &Number)> {
    match value.node() {
        Node::Number(n) => Some((Real::Finite(n), &ZERO)),
        Node::Special(Special::Infinity) => Some((Real::Infinity(false), &ZERO)),
        Node::Special(Special::NegativeInfinity) => Some((Real::Infinity(true), &ZERO)),
        Node::Add(terms) => {
            let [a, b] = terms.as_ref() else { return None };
            let (re, im) = if let Some(n) = a.as_number() {
                (n, imaginary(b)?)
            } else {
                (b.as_number()?, imaginary(a)?)
            };
            Some((Real::Finite(re), im))
        }
        _ => Some((Real::Finite(&ZERO), imaginary(value)?)),
    }
}

pub fn is_nan(value: &Expr) -> bool {
    matches!(value.node(), Node::Special(Special::NaN))
}

/// Equality to a Python numeric literal, when the expression has a numeric key.
pub fn keys_equal(a: &Expr, b: &Expr) -> Option<bool> {
    if is_nan(a) || is_nan(b) {
        return Some(false);
    }
    let (ar, ai) = parts(a)?;
    let (br, bi) = parts(b)?;
    Some(ar.equal(br) && (ai == bi || ai.cmp_value(bi).is_eq()))
}

pub fn key_hash(value: &Expr) -> Option<i64> {
    let (re, im) = parts(value)?;
    let hash = re
        .hash()
        .wrapping_add(IMAG.wrapping_mul(Real::Finite(im).hash()));
    Some(if hash == -1 { -2 } else { hash })
}
