//! Powers with symbolic exponents, and exponentials, of the parameters.
//!
//! `b**e` is taken apart into `b**(q*m)` for the terms `q*m` of the expanded
//! exponent, `q` rational and `m` a product of symbols and other factors.
//! For different bases and different `m` these are independent of each other
//! and of the parameters, as they are for positive parameters, so `b**m`
//! gets a value of its own, and `b**(n + 2) = b**2*b**n`,
//! `exp(2*a) = exp(a)**2`, and `6**n = 2**n*3**n` hold.

use crate::expr::{Expr, Node, Special};
use crate::number::Number;

use super::Stop;
use super::evaluation::Evaluation;
use super::field::prime_factors;

/// A rational factor and the other factors, in a fixed order.
pub(super) type Term = ((i64, i64), Vec<Expr>);

/// The most terms of an exponent.
const MAX_TERMS: usize = 64;

/// A base whose powers get a value of their own.
#[derive(Clone, PartialEq, Eq, Hash)]
pub(super) enum Base {
    Minus,
    Prime(u64),
    Other(Expr),
}

fn times(a: (i64, i64), b: (i64, i64)) -> Result<(i64, i64), Stop> {
    let n = a.0.checked_mul(b.0).ok_or(Stop::Decline)?;
    let d = a.1.checked_mul(b.1).ok_or(Stop::Decline)?;
    let g = num_integer::gcd(n, d).max(1);
    Ok((n / g, d / g))
}

fn rational(e: &Expr) -> Option<Result<(i64, i64), Stop>> {
    match e.as_number()? {
        Number::Integer(n) => Some(n.to_i64().map(|n| (n, 1)).ok_or(Stop::Decline)),
        Number::Rational(q) => Some(match (q.numer().to_i64(), q.denom().to_i64()) {
            (Some(n), Some(d)) => Ok((n, d)),
            _ => Err(Stop::Decline),
        }),
        _ => Some(Err(Stop::Decline)),
    }
}

/// The terms of the expanded exponent `e`.
pub(super) fn terms(e: &Expr) -> Result<Vec<Term>, Stop> {
    if let Some(q) = rational(e) {
        return Ok(vec![(q?, vec![])]);
    }
    let nested = |e: &Expr| crate::recursion::nested(|| terms(e)).map_err(|_| Stop::Decline)?;
    let mut found: Vec<Term> = vec![];
    match e.node() {
        Node::Add(args) => {
            for a in args.iter() {
                found.extend(nested(a)?);
            }
        }
        Node::Mul(args) => {
            found.push(((1, 1), vec![]));
            for a in args.iter() {
                let factor = nested(a)?;
                let mut product = vec![];
                for (q, m) in &found {
                    for (r, n) in &factor {
                        product.push((times(*q, *r)?, m.iter().chain(n).cloned().collect()));
                    }
                }
                found = product;
                if found.len() > MAX_TERMS {
                    return Err(Stop::Decline);
                }
            }
            for (_, m) in &mut found {
                crate::order::ordered(m);
            }
        }
        _ => found.push(((1, 1), vec![e.clone()])),
    }
    if found.len() > MAX_TERMS {
        return Err(Stop::Decline);
    }
    Ok(found)
}

/// Whether `m` is `I*pi`, for which `exp(m) = -1`.
fn is_half_turn(m: &[Expr]) -> bool {
    m.len() == 2
        && m.iter()
            .any(|f| matches!(f.node(), Node::Special(Special::Pi)))
        && m.iter()
            .any(|f| matches!(f.node(), Node::Special(Special::ImaginaryUnit)))
}

impl Evaluation<'_> {
    /// The numerator of `q` over the common denominator of the field's roots.
    fn over_root(&self, q: (i64, i64)) -> Result<i64, Stop> {
        let root = self.field.root as i64;
        if root % q.1 != 0 {
            return Err(Stop::Decline);
        }
        q.0.checked_mul(root / q.1).ok_or(Stop::Decline)
    }

    /// `base**(q*m)` for every term `q*m` of an exponent.
    pub(super) fn symbolic_power(&mut self, base: &Expr, exponent: &[Term]) -> Result<u64, Stop> {
        match base.node() {
            Node::Mul(args) => {
                let mut product = 1;
                for a in args.iter() {
                    let v = self.symbolic_power(a, exponent)?;
                    product = self.field.mul(product, v);
                }
                return Ok(product);
            }
            Node::Pow([b, x]) if rational(x).is_some() => {
                let q = rational(x).expect("a rational exponent")?;
                let exponent = exponent
                    .iter()
                    .map(|(r, m)| Ok((times(q, *r)?, m.clone())))
                    .collect::<Result<Vec<Term>, Stop>>()?;
                return self.symbolic_power(b, &exponent);
            }
            _ => {}
        }
        let mut product = 1;
        for (q, m) in exponent {
            let k = self.over_root(*q)?;
            let v = if m.is_empty() {
                self.rational_power(base, k)?
            } else {
                match rational(base) {
                    Some(b) => {
                        let (n, d) = b?;
                        let n = self.integer_power(n, m, k)?;
                        let d = self.integer_power(d, m, -k)?;
                        self.field.mul(n, d)
                    }
                    None if matches!(base.node(), Node::Special(Special::E)) && is_half_turn(m) => {
                        self.field.unity(k)
                    }
                    None => self.own_power(Base::Other(base.clone()), m, k)?,
                }
            };
            product = self.field.mul(product, v);
        }
        Ok(product)
    }

    fn integer_power(&mut self, n: i64, m: &[Expr], k: i64) -> Result<u64, Stop> {
        let mut product = 1;
        if n < 0 {
            // `(-1)**m` is 1 or -1 for an integer `m`.
            let integer =
                |f: &Expr| crate::assume::ask(f, crate::assume::Fact::Integer) != Some(false);
            if m.iter().all(integer)
                && m.iter()
                    .any(|f| crate::assume::ask(f, crate::assume::Fact::Integer) == Some(true))
            {
                return Err(Stop::Decline);
            }
            product = self.own_power(Base::Minus, m, k)?;
        }
        for (q, e) in prime_factors(n.unsigned_abs())? {
            let k = k.checked_mul(e as i64).ok_or(Stop::Decline)?;
            let v = self.own_power(Base::Prime(q), m, k)?;
            product = self.field.mul(product, v);
        }
        Ok(product)
    }

    /// The power `k/root` of the value that `base**m` has.
    fn own_power(&mut self, base: Base, m: &[Expr], k: i64) -> Result<u64, Stop> {
        let key = (base, m.to_vec());
        let v = match self.powers.get(&key) {
            Some(&v) => v,
            None => {
                let v = self.field.value(&mut self.state);
                self.powers.insert(key, v);
                v
            }
        };
        let v = self.field.nth_root(v, super::field::Roots::Positive)?;
        self.field.signed_power(v, k)
    }
}
