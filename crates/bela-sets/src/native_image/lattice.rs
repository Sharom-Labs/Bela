//! Affine images of the integers and of integer rays (`2*Integers + 1`,
//! `3*PositiveIntegers`): one canonical form per set, so that equal sets
//! compare equal, and exact subset decisions between them.
use crate::prelude::*;
use num_bigint::BigInt;
use num_rational::BigRational as Q;
use num_traits::{One, Signed, Zero};
use bela_core::set_node::{is_neg_oo, is_oo, set_kind};
use bela_core::{Compound, Context, Expr, Node, Number, Result};

/// Bound variables of native images are these fixed dummies, so that two
/// images of the same map are structurally equal whatever the callback
/// named its argument.
const IMAGE_VARIABLE: u64 = 0x5e75_0000_0000_0000;
const IMAGE_VARIABLES: u64 = 4096;

fn image_variable(c: &Context, i: usize) -> Result<Expr> {
    c.dummy(Some(&format!("n{i}")), &[], Some(IMAGE_VARIABLE + i as u64))
}

fn is_image_variable(e: &Expr) -> bool {
    let Node::Symbol(s) = e.node() else {
        return false;
    };
    s.dummy_index().is_some_and(|i| {
        let i = i.to_big();
        i >= BigInt::from(IMAGE_VARIABLE) && i < BigInt::from(IMAGE_VARIABLE + IMAGE_VARIABLES)
    })
}

/// Rename the bound variables to the fixed image variables. The renaming is
/// skipped when the body already mentions one of them (an image nested in
/// the body), where it could capture a variable.
pub(super) fn canonical_variables(
    c: &Context,
    variables: &[Expr],
    body: &Expr,
) -> Result<(Vec<Expr>, Expr)> {
    let unchanged = || Ok((variables.to_vec(), body.clone()));
    if variables.len() as u64 > IMAGE_VARIABLES
        || !variables
            .iter()
            .all(|v| matches!(v.node(), Node::Symbol(_)))
        || bela_core::traverse::post_order(std::slice::from_ref(body))
            .iter()
            .any(is_image_variable)
    {
        return unchanged();
    }
    let canonical = (0..variables.len())
        .map(|i| image_variable(c, i))
        .collect::<Result<Vec<_>>>()?;
    let pairs: Vec<(Expr, Expr)> = variables.iter().cloned().zip(canonical.clone()).collect();
    Ok((canonical, c.xreplace_pairs_pub(body, &pairs)))
}

/// The integer base of an affine image: all of ℤ, or the consecutive
/// integers from `start` upward (`up`) or downward.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Base {
    All,
    Ray { start: Q, up: bool },
}

pub(crate) fn exact(e: &Expr) -> Option<Q> {
    match e.node() {
        Node::Number(n @ (Number::Integer(_) | Number::Rational(_))) => n.to_big_rational(),
        _ => None,
    }
}

pub(crate) fn integer_base(set: &Expr) -> Option<Base> {
    let ray = |start: Q, up| start.is_integer().then_some(Base::Ray { start, up });
    match set_kind(set)? {
        Compound::Integers => Some(Base::All),
        Compound::Naturals => ray(Q::one(), true),
        Compound::Naturals0 => ray(Q::zero(), true),
        Compound::Range => {
            let [start, stop, step] = set.args() else {
                return None;
            };
            let step = exact(step)?;
            let one = Q::one();
            if step == one {
                match (exact(start), exact(stop)) {
                    (Some(s), None) if is_oo(stop) => ray(s, true),
                    (None, Some(e)) if is_neg_oo(start) => ray(e - one, false),
                    _ => None,
                }
            } else if step == -one.clone() {
                match (exact(start), exact(stop)) {
                    (Some(s), None) if is_neg_oo(stop) => ray(s, false),
                    (None, Some(e)) if is_oo(start) => ray(e + one, true),
                    _ => None,
                }
            } else {
                None
            }
        }
        _ => None,
    }
}

/// The native name of an integer ray: `PositiveIntegers`,
/// `NonNegativeIntegers`, `NegativeIntegers` or `NonPositiveIntegers`.
pub(crate) fn integer_set_name(set: &Expr) -> Option<&'static str> {
    let Base::Ray { start, up } = integer_base(set)? else {
        return None;
    };
    let start = start.to_integer();
    Some(match (up, start == BigInt::one(), start.is_zero()) {
        (true, true, _) => "PositiveIntegers",
        (true, _, true) => "NonNegativeIntegers",
        (false, _, true) => "NonPositiveIntegers",
        (false, _, _) if start == -BigInt::one() => "NegativeIntegers",
        _ => return None,
    })
}

/// `{a*n + b : n ∈ ℤ}` with `a > 0` and `0 <= b < a`, or
/// `{first + a*k : k = 0, 1, 2, ...}` with `a != 0`.
#[derive(Clone, Debug, PartialEq, Eq)]
enum Lattice {
    All { a: Q, b: Q },
    Ray { a: Q, first: Q },
}

fn normalize(base: Base, a: Q, b: Q) -> Option<Lattice> {
    if a.is_zero() {
        return None;
    }
    Some(match base {
        Base::All => {
            let a = a.abs();
            let b = &b - &a * (&b / &a).floor();
            Lattice::All { a, b }
        }
        // a*(start + k) + b, or a*(start - k) + b for a downward ray.
        Base::Ray { start, up } => Lattice::Ray {
            first: &a * &start + &b,
            a: if up { a } else { -a },
        },
    })
}

fn lattice(c: &Context, set: &Expr) -> Option<Lattice> {
    if let Some(base) = integer_base(set) {
        return normalize(base, Q::one(), Q::zero());
    }
    let (base, a, b) = super::unary_affine(c, set)?;
    normalize(integer_base(&base)?, exact(&a)?, exact(&b)?)
}

fn number(c: &Context, q: &Q) -> Expr {
    c.number(Number::from_big_rational(q.clone()))
}

fn ray_set(c: &Context, start: i64) -> Result<Expr> {
    c.range_new(&[c.integer(start), c.oo(), c.one()])
}

fn affine_set(c: &Context, base: Expr, a: &Q, b: &Q) -> Result<Expr> {
    let n = image_variable(c, 0)?;
    let body = c.add([c.mul([number(c, a), n.clone()])?, number(c, b)])?;
    let lambda = c.lambda_new(&c.tuple(std::slice::from_ref(&n))?, &body)?;
    c.imageset_new(&lambda, vec![base])
}

fn build(c: &Context, lattice: Lattice) -> Result<Expr> {
    match lattice {
        Lattice::All { a, b } if a.is_one() && b.is_zero() => {
            Ok(c.set_singleton(Compound::Integers))
        }
        Lattice::All { a, b } => affine_set(c, c.set_singleton(Compound::Integers), &a, &b),
        Lattice::Ray { a, first } if first.is_integer() && a.is_one() => {
            c.range_new(&[number(c, &first), c.oo(), c.one()])
        }
        Lattice::Ray { a, first } if first.is_integer() && a == -Q::one() => {
            c.range_new(&[c.neg_oo(), number(c, &(first + Q::one())), c.one()])
        }
        Lattice::Ray { a, first } if first == a => affine_set(c, ray_set(c, 1)?, &a, &Q::zero()),
        Lattice::Ray { a, first } => affine_set(c, ray_set(c, 0)?, &a, &first),
    }
}

/// The canonical form of the image of an integer base under `x -> a*x + b`
/// with exact rational `a != 0` and `b`, or `None` for any other image.
pub(super) fn affine_image(
    c: &Context,
    base: &Expr,
    variable: &Expr,
    body: &Expr,
) -> Result<Option<Expr>> {
    let Some(base) = integer_base(base) else {
        return Ok(None);
    };
    if !matches!(variable.node(), Node::Symbol(_)) {
        return Ok(None);
    }
    let Some([a, b]) = c
        .linear_coeffs(body, std::slice::from_ref(variable))
        .and_then(|v| <[Expr; 2]>::try_from(v).ok())
    else {
        return Ok(None);
    };
    let (Some(a), Some(b)) = (exact(&a), exact(&b)) else {
        return Ok(None);
    };
    normalize(base, a, b).map(|l| build(c, l)).transpose()
}

fn integral(q: &Q) -> bool {
    q.is_integer()
}

/// `left ⊆ right` for affine images of integer bases, decided exactly:
/// with two consecutive members of `left` in `right`, the step of `left`
/// is a multiple of the step of `right`; a two-sided lattice is never in a
/// one-sided ray.
pub fn subset(c: &Context, left: &Expr, right: &Expr) -> Option<bool> {
    let (x, y) = (lattice(c, left)?, lattice(c, right)?);
    Some(match (x, y) {
        (Lattice::All { a, b }, Lattice::All { a: c2, b: d }) => {
            integral(&(&a / &c2)) && integral(&((b - d) / &c2))
        }
        (Lattice::Ray { a, first }, Lattice::All { a: c2, b: d }) => {
            integral(&(&a / &c2)) && integral(&((first - d) / &c2))
        }
        (Lattice::All { .. }, Lattice::Ray { .. }) => false,
        (Lattice::Ray { a, first }, Lattice::Ray { a: c2, first: f2 }) => {
            let p = &a / &c2;
            let q = (first - f2) / &c2;
            p.is_positive() && integral(&p) && integral(&q) && !q.is_negative()
        }
    })
}
