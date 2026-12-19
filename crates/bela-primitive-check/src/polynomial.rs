//! Independent bounded checker: interpret a whitelist as QQ[X].  Nothing is
//! cancelled, simplified, sampled, or delegated to Rubi or to core diff.
use num_rational::BigRational as Q;
use bela_core::{Expr, Node};

const DEGREE: usize = 6;
const NODES: usize = 128;
type Poly = [Q; DEGREE + 1];

pub fn int(e: &Expr) -> Option<i64> {
    let Node::Number(n) = e.node() else {
        return None;
    };
    n.as_integer()?.to_i64()
}

fn zero() -> Poly {
    std::array::from_fn(|_| Q::default())
}

fn bounded(q: &Q) -> bool {
    q.numer().bits() <= 128 && q.denom().bits() <= 128
}

fn mul(a: &Poly, b: &Poly) -> Option<Poly> {
    let mut c = zero();
    for (i, u) in a.iter().enumerate().filter(|(_, q)| **q != Q::default()) {
        for (j, v) in b.iter().enumerate().filter(|(_, q)| **q != Q::default()) {
            let target = c.get_mut(i + j)?;
            *target += u * v;
            if !bounded(target) {
                return None;
            }
        }
    }
    Some(c)
}

fn read(e: &Expr, x: &Expr, fuel: &mut usize, depth: usize) -> Option<Poly> {
    *fuel = fuel.checked_sub(1)?;
    if depth > 12 {
        return None;
    }
    let mut out = zero();
    match e.node() {
        Node::Number(n) => {
            let (p, q) = n.as_fraction()?;
            let (p, q) = (p.to_i64()?, q.to_i64()?);
            if p.unsigned_abs() > 4_194_304 || !(1..=1024).contains(&q) {
                return None;
            }
            out[0] = Q::new(p.into(), q.into());
        }
        Node::Symbol(_) if e == x => out[1] = Q::from_integer(1.into()),
        Node::Add(xs) => {
            for a in xs {
                for (c, d) in out.iter_mut().zip(read(a, x, fuel, depth + 1)?) {
                    *c += d;
                    if !bounded(c) {
                        return None;
                    }
                }
            }
        }
        Node::Mul(xs) => {
            out[0] = Q::from_integer(1.into());
            for a in xs {
                out = mul(&out, &read(a, x, fuel, depth + 1)?)?;
            }
        }
        Node::Pow([base, power]) => {
            let n = int(power)?;
            if !(1..=DEGREE as i64).contains(&n) {
                return None;
            }
            let b = read(base, x, fuel, depth + 1)?;
            out[0] = Q::from_integer(1.into());
            for _ in 0..n {
                out = mul(&out, &b)?;
            }
        }
        _ => return None,
    }
    Some(out)
}

/// Exact target coefficients shared by proofs on the same input.
pub struct Target<'a>(Poly, &'a Expr);

impl<'a> Target<'a> {
    pub fn compile(f: &Expr, x: &'a Expr) -> Option<Self> {
        read(f, x, &mut { NODES }, 0).map(|p| Self(p, x))
    }

    pub fn check(&self, candidate: &Expr) -> Option<bool> {
        let p = read(candidate, self.1, &mut { NODES }, 0)?;
        let f = &self.0;
        Some(
            f[DEGREE] == Q::default()
                && (1..=DEGREE).all(|i| p[i].clone() * Q::from_integer(i.into()) == f[i - 1]),
        )
    }
}

pub fn primitive_verdict(f: &Expr, x: &Expr, candidate: &Expr) -> Option<bool> {
    Target::compile(f, x)?.check(candidate)
}

pub fn primitive(f: &Expr, x: &Expr, candidate: &Expr) -> bool {
    primitive_verdict(f, x, candidate) == Some(true)
}

pub fn affine_power(f: &Expr, x: &Expr) -> bool {
    let Node::Pow([base, exponent]) = f.node() else {
        return false;
    };
    if !int(exponent).is_some_and(|n| (2..=5).contains(&n)) {
        return false;
    }
    // First check the raw syntax so a collapsed/cancelled pole cannot enter.
    let Node::Add(parts) = base.node() else {
        return false;
    };
    if parts.len() != 2 {
        return false;
    }
    let small = |e: &Expr| int(e).is_some_and(|n| n != 0 && n.unsigned_abs() <= 8);
    let linear = |e: &Expr| {
        e == x
            || matches!(e.node(), Node::Mul(xs) if xs.len() == 2 && ((small(&xs[0]) && &xs[1] == x) || (small(&xs[1]) && &xs[0] == x)))
    };
    (small(&parts[0]) && linear(&parts[1])) || (small(&parts[1]) && linear(&parts[0]))
}

/// Substitute the explicit polynomial into the original residual `y' - f`
/// and into `y(at) - value`. Neither equation is normalized by the producer.
pub fn ivp(f: &Expr, x: &Expr, candidate: &Expr, at: &Expr, value: &Expr) -> Option<bool> {
    let at = constant(at)?;
    let value = constant(value)?;
    let derivative = primitive_verdict(f, x, candidate)?;
    let p = read(candidate, x, &mut { NODES }, 0)?;
    let actual = p.into_iter().rfold(Q::default(), |acc, q| acc * &at + q);
    Some(derivative && actual == value)
}

fn constant(e: &Expr) -> Option<Q> {
    if !matches!(e.node(), Node::Number(_)) {
        return None;
    }
    Some(read(e, e, &mut { NODES }, 0)?[0].clone())
}

pub fn ivp_domain(f: &Expr, x: &Expr, at: &Expr, value: &Expr) -> bool {
    read(f, x, &mut { NODES }, 0).is_some_and(|p| p[DEGREE] == Q::default())
        && constant(at).is_some()
        && constant(value).is_some()
}
