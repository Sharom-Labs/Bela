//! The numerator as a polynomial with coefficients modulo a prime.

use crate::expr::{Expr, Func, Node, Special};
use crate::hash::{ExprMap, MixBuildHasher};
use crate::number::Number;

use super::Stop;
use super::field::{Field, Roots};
use super::powers::{Base, terms};

/// A monomial in `V`, its exponents packed with its total degree at the top,
/// and the column of an unknown (0: none).
pub(super) type Key = (u128, u32);

/// A polynomial in `V`, linear in the unknowns.
pub(super) struct Poly {
    pub(super) terms: hashbrown::HashMap<Key, u64, MixBuildHasher>,
    /// The total degree, or a bound of it.
    pub(super) degree: u64,
    unknowns: bool,
}

impl Poly {
    /// The lowest total degree of a term, which starts at the bit `top`.
    pub(super) fn lowest_degree(&self, top: u32) -> Option<u64> {
        self.terms.keys().map(|k| (k.0 >> top) as u64).min()
    }
}

pub(super) struct Evaluation<'a> {
    pub(super) field: Field,
    pub(super) state: u64,
    /// The generators: an index in `V`, or an unknown's column.
    pub(super) gens: &'a ExprMap<Gen>,
    /// The nodes with a generator inside.
    pub(super) varying: &'a crate::hash::ExprSet,
    /// The bits of an exponent.
    pub(super) bits: u32,
    /// Where the total degree starts.
    pub(super) top: u32,
    /// Only the terms up to this total degree are wanted.
    pub(super) highest: u64,
    /// The unknowns are zero.
    pub(super) without_unknowns: bool,
    /// Term products that may still be made.
    pub(super) budget: usize,
    pub(super) values: ExprMap<u64>,
    /// The values of powers with a symbolic exponent.
    pub(super) powers: std::collections::HashMap<(Base, Vec<Expr>), u64>,
}

#[derive(Clone, Copy)]
pub(super) enum Gen {
    Variable(usize),
    Unknown(u32),
}

impl Evaluation<'_> {
    pub(super) fn constant(&mut self, e: &Expr) -> Result<u64, Stop> {
        if let Some(&v) = self.values.get(e) {
            return Ok(v);
        }
        let v = crate::recursion::nested(|| self.constant_raw(e)).map_err(|_| Stop::Decline)??;
        self.values.insert(e.clone(), v);
        Ok(v)
    }

    fn constant_raw(&mut self, e: &Expr) -> Result<u64, Stop> {
        let p = self.field.p;
        Ok(match e.node() {
            Node::Number(Number::Integer(n)) => self.field.integer(n),
            Node::Number(Number::Rational(q)) => {
                let d = self.field.invert(self.field.integer(q.denom()))?;
                self.field.mul(self.field.integer(q.numer()), d)
            }
            Node::Special(Special::ImaginaryUnit) => self.field.unity(self.field.root as i64 / 2),
            Node::Func(Func::Exp, args) => {
                let exponent = terms(&args[0])?;
                self.symbolic_power(&args[0].context().special(Special::E), &exponent)?
            }
            Node::Symbol(_)
            | Node::Special(Special::Pi | Special::E | Special::EulerGamma | Special::Catalan)
            | Node::Func(..) => self.field.value(&mut self.state),
            Node::Add(args) => {
                let mut sum = 0;
                for a in args.iter() {
                    sum = (sum + self.constant(a)?) % p;
                }
                sum
            }
            Node::Mul(args) => {
                let mut product = 1;
                for a in args.iter() {
                    let v = self.constant(a)?;
                    product = self.field.mul(product, v);
                }
                product
            }
            Node::Pow([b, x]) => match x.as_number() {
                Some(Number::Integer(n)) => {
                    let v = self.constant(b)?;
                    self.field
                        .signed_power(v, n.to_i64().ok_or(Stop::Decline)?)?
                }
                Some(Number::Rational(q)) => {
                    let (n, d) = (q.numer().to_i64(), q.denom().to_i64());
                    let (Some(n), Some(d)) = (n, d) else {
                        return Err(Stop::Decline);
                    };
                    let k = n
                        .checked_mul(self.field.root as i64 / d)
                        .ok_or(Stop::Decline)?;
                    self.rational_power(b, k)?
                }
                None => {
                    let exponent = terms(x)?;
                    self.symbolic_power(b, &exponent)?
                }
                _ => return Err(Stop::Decline),
            },
            _ => return Err(Stop::Decline),
        })
    }

    /// `b**(k/root)`.
    pub(super) fn rational_power(&mut self, b: &Expr, k: i64) -> Result<u64, Stop> {
        match b.as_number() {
            Some(Number::Integer(b)) => {
                self.field.integer_root(b.to_i64().ok_or(Stop::Decline)?, k)
            }
            Some(Number::Rational(b)) => {
                let (n, d) = (b.numer().to_i64(), b.denom().to_i64());
                let (Some(n), Some(d)) = (n, d) else {
                    return Err(Stop::Decline);
                };
                let d = k.checked_neg().map(|k| self.field.integer_root(d, k));
                let d = d.ok_or(Stop::Decline)??;
                Ok(self.field.mul(self.field.integer_root(n, k)?, d))
            }
            Some(_) => Err(Stop::Decline),
            None => {
                let v = self.constant(b)?;
                // The roots of positive numbers are multiplicative
                // (`sqrt(2 + sqrt(2))*sqrt(2 - sqrt(2)) = sqrt(2)`).
                // For other bases it depends on the parameters, so
                // that either root is right.
                let which = if !crate::assume::is_number(b) {
                    Roots::Any
                } else if crate::assume::ask(b, crate::assume::Fact::Negative) == Some(true) {
                    Roots::Negative
                } else {
                    Roots::Positive
                };
                let v = self.field.nth_root(v, which)?;
                self.field.signed_power(v, k)
            }
        }
    }

    fn monomial(key: Key, degree: u64) -> Poly {
        let mut terms = hashbrown::HashMap::with_hasher(MixBuildHasher::default());
        terms.insert(key, 1);
        Poly {
            terms,
            degree,
            unknowns: key.1 != 0,
        }
    }

    fn constant_poly(v: u64) -> Poly {
        let mut poly = Self::monomial((0, 0), 0);
        poly.terms.retain(|_, c| {
            *c = v;
            v != 0
        });
        poly
    }

    fn poly(&mut self, e: &Expr) -> Result<Poly, Stop> {
        if let Some(g) = self.gens.get(e) {
            return Ok(match *g {
                Gen::Variable(_) if self.highest == 0 => Self::constant_poly(0),
                Gen::Variable(i) => {
                    let exponent = 1u128 << (i as u32 * self.bits);
                    Self::monomial((exponent | 1 << self.top, 0), 1)
                }
                Gen::Unknown(_) if self.without_unknowns => Self::constant_poly(0),
                Gen::Unknown(j) => Self::monomial((0, j), 0),
            });
        }
        if !self.varying.contains(e) {
            let v = self.constant(e)?;
            return Ok(Self::constant_poly(v));
        }
        match e.node() {
            Node::Add(args) => {
                let mut sum = self.child(&args[0])?;
                for a in &args[1..] {
                    let q = self.child(a)?;
                    self.spend(q.terms.len())?;
                    sum.degree = sum.degree.max(q.degree);
                    sum.unknowns |= q.unknowns;
                    for (k, c) in q.terms {
                        add_term(&mut sum.terms, k, c, self.field.p);
                    }
                }
                Ok(sum)
            }
            Node::Mul(args) => {
                let mut factors = vec![];
                for a in args.iter() {
                    factors.push(self.child(a)?);
                }
                // The smallest products first.
                factors.sort_by_key(|q| q.terms.len());
                let mut factors = factors.into_iter();
                let mut product = factors.next().ok_or(Stop::Decline)?;
                for q in factors {
                    product = self.mul(&product, &q)?;
                }
                Ok(product)
            }
            Node::Pow([b, x]) => {
                let n = match x.as_number() {
                    Some(Number::Integer(n)) => n.to_i64().filter(|n| (2..=64).contains(n)),
                    _ => None,
                };
                let n = n.ok_or(Stop::Decline)?;
                let b = self.child(b)?;
                let mut product = self.mul(&b, &b)?;
                for _ in 2..n {
                    product = self.mul(&product, &b)?;
                }
                Ok(product)
            }
            _ => Err(Stop::Decline),
        }
    }

    pub(super) fn child(&mut self, e: &Expr) -> Result<Poly, Stop> {
        crate::recursion::nested(|| self.poly(e)).map_err(|_| Stop::Decline)?
    }

    fn spend(&mut self, terms: usize) -> Result<(), Stop> {
        bela_par::work::charge(terms);
        self.budget = self.budget.checked_sub(terms).ok_or(Stop::Decline)?;
        if bela_par::work::stop() {
            return Err(Stop::Decline);
        }
        Ok(())
    }

    fn mul(&mut self, a: &Poly, b: &Poly) -> Result<Poly, Stop> {
        let degree = (a.degree + b.degree).min(self.highest);
        // Two unknowns in a term are an error of the exact solver.
        if (a.unknowns && b.unknowns) || (a.degree + b.degree) >> self.bits != 0 {
            return Err(Stop::Decline);
        }
        // By total degree, so that what is above the highest one is skipped.
        let (a, b) = if a.terms.len() < b.terms.len() {
            (b, a)
        } else {
            (a, b)
        };
        let mut factor: Vec<(Key, u64)> = b.terms.iter().map(|(k, c)| (*k, *c)).collect();
        factor.sort_unstable();
        let unknowns = a.unknowns || b.unknowns;
        let mut terms =
            hashbrown::HashMap::with_capacity_and_hasher(a.terms.len(), MixBuildHasher::default());
        for (ka, ca) in &a.terms {
            let room = self.highest - (ka.0 >> self.top) as u64;
            let end = factor.partition_point(|(kb, _)| (kb.0 >> self.top) as u64 <= room);
            self.spend(end)?;
            for (kb, cb) in &factor[..end] {
                let c = self.field.mul(*ca, *cb);
                add_term(&mut terms, (ka.0 + kb.0, ka.1 + kb.1), c, self.field.p);
            }
        }
        Ok(Poly {
            terms,
            degree,
            unknowns,
        })
    }
}

fn add_term(terms: &mut hashbrown::HashMap<Key, u64, MixBuildHasher>, k: Key, c: u64, p: u64) {
    match terms.entry(k) {
        hashbrown::hash_map::Entry::Occupied(mut e) => {
            let v = (*e.get() + c) % p;
            if v == 0 {
                e.remove();
            } else {
                *e.get_mut() = v;
            }
        }
        hashbrown::hash_map::Entry::Vacant(e) => {
            if c != 0 {
                e.insert(c);
            }
        }
    }
}
