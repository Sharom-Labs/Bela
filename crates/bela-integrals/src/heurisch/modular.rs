//! A quick proof that `heurisch`'s linear system has no solution.
//!
//! Most systems have none, and over the parameters of the integrand that is
//! expensive to find out: the numerator is expanded, and the elimination
//! runs, over rational functions of the parameters. Here the parameters take
//! random values modulo a prime first. A solution over the parameters gives
//! one modulo the prime unless a denominator happens to vanish there, so a
//! system without a solution modulo two primes has none; the chance that it
//! has one after all is about `(degree / 2**30)**2`, and then an integral
//! stays unevaluated. Only [`Verdict::Inconsistent`] says anything: the exact
//! solver finds every solution.
//!
//! The parameters are what the exact arithmetic treats as independent:
//! symbols, constants, and logarithms, trigonometric and hyperbolic functions
//! of parameters. A power with a rational exponent needs a root modulo the
//! prime, one for each base, so that `b**(1/2)*b**(1/2) = b` and
//! `6**(1/2) = 2**(1/2)*3**(1/2)` hold there too. The prime and the values are
//! drawn until every root exists. What has other algebraic relations (`exp`,
//! symbolic powers, floats) is left to the exact solver.
#[allow(unused_imports)]
use crate::prelude::*;

use num_integer::Integer as _;

use crate::expr::{Expr, Func, Node, Special};
use crate::hash::{ExprMap, MixBuildHasher};
use crate::number::{Integer, Number};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Verdict {
    /// No values of the unknowns solve the system.
    Inconsistent,
    /// It may have a solution.
    Unknown,
}

/// Why an evaluation stops.
enum Stop {
    /// The system is not of the form handled here, or too large.
    Decline,
    /// A root or a reciprocal does not exist for these values.
    Redraw,
}

/// The largest common denominator of rational exponents.
const MAX_ROOT: u64 = 12;
/// Primes and values drawn before giving up on the roots.
const DRAWS: u64 = 400;
/// Term products of one expansion, and field operations of one elimination.
const EXPANSION: usize = 10_000_000;
const ELIMINATION: usize = 200_000_000;

fn random(state: &mut u64) -> u64 {
    // splitmix64: the same values on every run.
    *state = state.wrapping_add(0x9e37_79b9_7f4a_7c15);
    let mut z = *state;
    z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
    z ^ (z >> 31)
}

fn power(mut b: u64, mut e: u64, p: u64) -> u64 {
    let mut r = 1;
    b %= p;
    while e > 0 {
        if e & 1 == 1 {
            r = r * b % p;
        }
        b = b * b % p;
        e >>= 1;
    }
    r
}

/// Whether `n`, between `2**30` and `2**31`, is prime: Miller-Rabin, whose
/// bases 2, 3, 5 and 7 decide every number below 3,215,031,751.
fn is_prime(n: u64) -> bool {
    if [2, 3, 5, 7, 11, 13, 17, 19, 23].iter().any(|q| n % q == 0) {
        return false;
    }
    let s = (n - 1).trailing_zeros();
    [2, 3, 5, 7].iter().all(|&a| {
        let mut x = power(a, (n - 1) >> s, n);
        if x == 1 || x == n - 1 {
            return true;
        }
        (1..s).any(|_| {
            x = x * x % n;
            x == n - 1
        })
    })
}

/// The integers modulo `p = split*rest + 1`, with `split` and `rest`
/// coprime and `split` a multiple of `2*root`. An element whose power `rest`
/// is 1 has a root of degree `split`.
struct Field {
    p: u64,
    root: u64,
    split: u64,
    rest: u64,
    /// `1/split` modulo `rest`.
    inverse: u64,
    /// An element whose power `root` is `-1`.
    unity: u64,
}

impl Field {
    fn draw(root: u64, state: &mut u64) -> Field {
        // `sqrt(2)` exists only modulo primes that are 1 or 7 modulo 8.
        let k = if root.is_multiple_of(2) { 4 * root } else { 2 * root };
        loop {
            let rest = (1 << 30) / k + random(state) % ((1 << 30) / k);
            let p = k * rest + 1;
            if rest.gcd(&k) != 1 || !is_prime(p) {
                continue;
            }
            let g = (k as i64).extended_gcd(&(rest as i64));
            let inverse = g.x.rem_euclid(rest as i64) as u64;
            // An element of order exactly `split`, then one of order `2*root`.
            let unity = loop {
                let u = power(1 + random(state) % (p - 1), rest, p);
                let primitive = (2..=k)
                    .filter(|q| k.is_multiple_of(*q) && is_small_prime(*q))
                    .all(|q| power(u, k / q, p) != 1);
                if primitive {
                    break power(u, k / (2 * root), p);
                }
            };
            return Field {
                p,
                root,
                split: k,
                rest,
                inverse,
                unity,
            };
        }
    }

    fn mul(&self, a: u64, b: u64) -> u64 {
        a * b % self.p
    }

    fn invert(&self, a: u64) -> Result<u64, Stop> {
        if a == 0 {
            return Err(Stop::Redraw);
        }
        Ok(power(a, self.p - 2, self.p))
    }

    /// A value that has a root: a power `split` of a random element.
    fn value(&self, state: &mut u64) -> u64 {
        power(1 + random(state) % (self.p - 1), self.split, self.p)
    }

    /// The power `1/root` of a power `split`, always the same one.
    fn nth_root(&self, a: u64) -> Result<u64, Stop> {
        if a == 0 || power(a, self.rest, self.p) != 1 {
            return Err(Stop::Redraw);
        }
        Ok(power(a, self.split / self.root * self.inverse % self.rest, self.p))
    }

    fn integer(&self, n: &Integer) -> u64 {
        match n.to_i64() {
            Some(n) => n.rem_euclid(self.p as i64) as u64,
            None => {
                let r = n.to_big().mod_floor(&num_bigint::BigInt::from(self.p));
                u64::try_from(r).expect("a residue")
            }
        }
    }

    /// `b**(k/root)` of an integer, the product over its primes.
    fn integer_root(&self, n: i64, k: i64) -> Result<u64, Stop> {
        let mut rest = n.unsigned_abs();
        let mut r = 1;
        if n < 0 {
            r = power(self.unity, k.rem_euclid(2 * self.root as i64) as u64, self.p);
        }
        let mut q = 2;
        while rest > 1 {
            if q * q > rest {
                q = rest;
            }
            if q > 100_000 && q != rest {
                return Err(Stop::Decline);
            }
            let mut root = None;
            while rest.is_multiple_of(q) {
                rest /= q;
                let v = match root {
                    Some(v) => v,
                    None => self.nth_root(q % self.p)?,
                };
                root = Some(v);
                r = self.mul(r, self.signed_power(v, k)?);
            }
            q += 1;
        }
        Ok(r)
    }

    fn signed_power(&self, b: u64, k: i64) -> Result<u64, Stop> {
        let b = if k < 0 { self.invert(b)? } else { b };
        Ok(power(b, k.unsigned_abs(), self.p))
    }
}

fn is_small_prime(n: u64) -> bool {
    n > 1 && (2..n).all(|d| !n.is_multiple_of(d))
}

/// A monomial in `V`, its exponents packed, and the column of an unknown
/// (0: none).
type Key = (u128, u32);

/// A polynomial in `V`, linear in the unknowns.
struct Poly {
    terms: hashbrown::HashMap<Key, u64, MixBuildHasher>,
    /// A bound of the exponents.
    degree: u64,
    unknowns: bool,
}

struct Evaluation<'a> {
    field: Field,
    state: u64,
    /// The generators: an index in `V`, or an unknown's column.
    gens: &'a ExprMap<Gen>,
    /// The nodes with a generator inside.
    varying: &'a crate::hash::ExprSet,
    bits: u32,
    budget: usize,
    values: ExprMap<u64>,
}

#[derive(Clone, Copy)]
enum Gen {
    Variable(usize),
    Unknown(u32),
}

impl Evaluation<'_> {
    fn constant(&mut self, e: &Expr) -> Result<u64, Stop> {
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
            Node::Special(Special::ImaginaryUnit) => {
                power(self.field.unity, self.field.root / 2, p)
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
                    match b.as_number() {
                        Some(Number::Integer(b)) => self
                            .field
                            .integer_root(b.to_i64().ok_or(Stop::Decline)?, k)?,
                        Some(Number::Rational(b)) => {
                            let (n, d) = (b.numer().to_i64(), b.denom().to_i64());
                            let (Some(n), Some(d)) = (n, d) else {
                                return Err(Stop::Decline);
                            };
                            let d = k.checked_neg().map(|k| self.field.integer_root(d, k));
                            let d = d.ok_or(Stop::Decline)??;
                            self.field.mul(self.field.integer_root(n, k)?, d)
                        }
                        Some(_) => return Err(Stop::Decline),
                        None => {
                            let v = self.constant(b)?;
                            let v = self.field.nth_root(v)?;
                            self.field.signed_power(v, k)?
                        }
                    }
                }
                _ => return Err(Stop::Decline),
            },
            _ => return Err(Stop::Decline),
        })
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

    fn poly(&mut self, e: &Expr) -> Result<Poly, Stop> {
        if let Some(g) = self.gens.get(e) {
            return Ok(match *g {
                Gen::Variable(i) => Self::monomial((1 << (i as u32 * self.bits), 0), 1),
                Gen::Unknown(j) => Self::monomial((0, j), 0),
            });
        }
        if !self.varying.contains(e) {
            let v = self.constant(e)?;
            let mut one = Self::monomial((0, 0), 0);
            one.terms.retain(|_, c| {
                *c = v;
                v != 0
            });
            return Ok(one);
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

    fn child(&mut self, e: &Expr) -> Result<Poly, Stop> {
        crate::recursion::nested(|| self.poly(e)).map_err(|_| Stop::Decline)?
    }

    fn spend(&mut self, terms: usize) -> Result<(), Stop> {
        self.budget = self.budget.checked_sub(terms).ok_or(Stop::Decline)?;
        Ok(())
    }

    fn mul(&mut self, a: &Poly, b: &Poly) -> Result<Poly, Stop> {
        let degree = a.degree + b.degree;
        // Two unknowns in a term are an error of the exact solver.
        if (a.unknowns && b.unknowns) || degree >> self.bits != 0 {
            return Err(Stop::Decline);
        }
        self.spend(a.terms.len().saturating_mul(b.terms.len()))?;
        let mut terms = hashbrown::HashMap::with_capacity_and_hasher(
            a.terms.len().max(b.terms.len()),
            MixBuildHasher::default(),
        );
        for (ka, ca) in &a.terms {
            for (kb, cb) in &b.terms {
                let c = self.field.mul(*ca, *cb);
                add_term(&mut terms, (ka.0 + kb.0, ka.1 + kb.1), c, self.field.p);
            }
        }
        Ok(Poly {
            terms,
            degree,
            unknowns: a.unknowns || b.unknowns,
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

/// Whether the equations (one per monomial in `V`: the coefficients of the
/// unknowns 1 to `n`, and the constant in column 0) have a solution.
fn consistent(poly: &Poly, n: usize, field: &Field) -> Result<bool, Stop> {
    let p = field.p;
    let mut rows: std::collections::BTreeMap<u128, Vec<(usize, u64)>> = Default::default();
    for (&(m, j), &c) in &poly.terms {
        // The constant in the last column.
        let column = if j == 0 { n } else { j as usize - 1 };
        rows.entry(m).or_default().push((column, c));
    }
    let mut rows: Vec<_> = rows.into_values().collect();
    // Short rows first keep the rows sparse; the sort is stable.
    rows.sort_by_key(Vec::len);
    let mut budget = ELIMINATION;
    // The reduced rows by their first column, where they are 1.
    let mut pivots: Vec<Option<Vec<(usize, u64)>>> = vec![None; n];
    let mut dense = vec![0u64; n + 1];
    for row in rows {
        dense.fill(0);
        for (j, c) in row {
            dense[j] = c;
        }
        let mut first = None;
        for j in 0..n {
            let c = dense[j];
            if c == 0 {
                continue;
            }
            let Some(pivot) = &pivots[j] else {
                first = first.or(Some(j));
                continue;
            };
            budget = budget.checked_sub(pivot.len()).ok_or(Stop::Decline)?;
            for &(k, v) in pivot {
                dense[k] = (dense[k] + (p - c) * v) % p;
            }
        }
        match first {
            None if dense[n] != 0 => return Ok(false),
            None => {}
            Some(j) => {
                let inverse = field.invert(dense[j])?;
                pivots[j] = Some(
                    (j..=n)
                        .filter(|&k| dense[k] != 0)
                        .map(|k| (k, field.mul(dense[k], inverse)))
                        .collect(),
                );
            }
        }
        budget = budget.checked_sub(n).ok_or(Stop::Decline)?;
    }
    Ok(true)
}

/// Whether the values of the unknowns `coeffs` can make `numer`, a
/// polynomial in `vs`, vanish.
pub(crate) fn verdict(numer: &Expr, vs: &[Expr], coeffs: &[Expr]) -> Verdict {
    let mut gens: ExprMap<Gen> = Default::default();
    for (i, v) in vs.iter().enumerate() {
        gens.insert(v.clone(), Gen::Variable(i));
    }
    for (j, k) in coeffs.iter().enumerate() {
        gens.insert(k.clone(), Gen::Unknown(j as u32 + 1));
    }
    if vs.is_empty() || vs.len() > 16 || gens.len() != vs.len() + coeffs.len() {
        return Verdict::Unknown;
    }
    let mut varying: crate::hash::ExprSet = Default::default();
    let mut root = 1u64;
    let mut constants = vec![];
    for e in crate::traverse::post_order(std::slice::from_ref(numer)) {
        if gens.contains_key(&e) || e.args().iter().any(|a| varying.contains(a)) {
            varying.insert(e.clone());
        } else {
            constants.push(e.clone());
        }
        let known = match e.node() {
            Node::Number(Number::Integer(_) | Number::Rational(_))
            | Node::Add(_)
            | Node::Mul(_)
            | Node::Special(Special::Pi | Special::E | Special::EulerGamma | Special::Catalan) => {
                true
            }
            Node::Special(Special::ImaginaryUnit) => {
                root = root.lcm(&2);
                true
            }
            Node::Symbol(_) => crate::assume::commutes(&e),
            Node::Pow([_, x]) => match x.as_number() {
                Some(Number::Integer(_)) => true,
                Some(Number::Rational(q)) => match q.denom().to_i64() {
                    Some(d) if d <= MAX_ROOT as i64 => {
                        root = root.lcm(&(d as u64));
                        root <= MAX_ROOT
                    }
                    _ => false,
                },
                _ => false,
            },
            Node::Func(f, _) => matches!(
                f,
                Func::Log
                    | Func::Sin
                    | Func::Cos
                    | Func::Tan
                    | Func::Asin
                    | Func::Acos
                    | Func::Atan
                    | Func::Sinh
                    | Func::Cosh
                    | Func::Tanh
                    | Func::Asinh
                    | Func::Acosh
                    | Func::Atanh
            ),
            _ => false,
        };
        if !known {
            return Verdict::Unknown;
        }
    }
    let bits = (128 / vs.len() as u32).min(32);
    let mut agreed = 0;
    let mut state = 0;
    for _ in 0..DRAWS {
        let mut evaluation = Evaluation {
            field: Field::draw(root, &mut state),
            state,
            gens: &gens,
            varying: &varying,
            bits,
            budget: EXPANSION,
            values: Default::default(),
        };
        // The constants first: whether their roots exist decides the draw.
        let found = constants
            .iter()
            .try_for_each(|e| evaluation.constant(e).map(drop))
            .and_then(|()| evaluation.child(numer))
            .and_then(|q| consistent(&q, coeffs.len(), &evaluation.field));
        state = evaluation.state;
        match found {
            Ok(false) if agreed == 1 => return Verdict::Inconsistent,
            Ok(false) => agreed += 1,
            Err(Stop::Redraw) => {}
            Ok(true) | Err(Stop::Decline) => return Verdict::Unknown,
        }
    }
    Verdict::Unknown
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Context;

    /// The verdict on `text` in the variables `x, y` and the unknowns `A, B`.
    fn verdict_of(build: impl Fn(&Context, &[Expr]) -> Expr) -> Verdict {
        let c = Context::new();
        crate::test_support::install_subsystems();
        let s: Vec<Expr> = ["x", "y", "A", "B", "a", "b"].map(|s| c.symbol(s)).to_vec();
        verdict(&build(&c, &s), &s[..2], &s[2..4])
    }

    #[test]
    fn a_system_with_a_solution_is_never_called_inconsistent() {
        // (A*a - 1)*x + (B*(a + b) - a*A)*y
        let v = verdict_of(|c, s| {
            let first = c.sub_(&c.mul_(vec![s[2].clone(), s[4].clone()]), &c.one());
            let sum = c.add_(vec![s[4].clone(), s[5].clone()]);
            let second = c.sub_(
                &c.mul_(vec![s[3].clone(), sum]),
                &c.mul_(vec![s[4].clone(), s[2].clone()]),
            );
            c.add_(vec![
                c.mul_(vec![first, s[0].clone()]),
                c.mul_(vec![second, s[1].clone()]),
            ])
        });
        assert_eq!(v, Verdict::Unknown);
    }

    #[test]
    fn contradicting_equations_are_found() {
        // (A - a)*x + (A - b)*y
        let v = verdict_of(|c, s| {
            c.add_(vec![
                c.mul_(vec![c.sub_(&s[2], &s[4]), s[0].clone()]),
                c.mul_(vec![c.sub_(&s[2], &s[5]), s[1].clone()]),
            ])
        });
        assert_eq!(v, Verdict::Inconsistent);
    }

    /// `(A - u)*x + (A - v)*y` has a solution if and only if `u = v`.
    fn equal(build: impl Fn(&Context, &[Expr]) -> (Expr, Expr)) -> bool {
        verdict_of(|c, s| {
            let (u, v) = build(c, s);
            c.add_(vec![
                c.mul_(vec![c.sub_(&s[2], &u), s[0].clone()]),
                c.mul_(vec![c.sub_(&s[2], &v), s[1].clone()]),
            ])
        }) == Verdict::Unknown
    }

    #[test]
    fn roots_keep_their_relations() {
        // Products of roots inside sums, so that nothing evaluates early.
        assert!(equal(|c, _| {
            let (two, three, six) = (c.int(2).sqrt(), c.int(3).sqrt(), c.int(6).sqrt());
            let square = c.pow_(&c.add_(vec![two, three]), &c.int(2));
            (square, c.add_(vec![c.int(5), c.mul_(vec![c.int(2), six])]))
        }));
        assert!(equal(|c, s| {
            let root = c.add_(vec![s[4].clone(), s[5].clone()]).sqrt();
            let square = c.pow_(&c.add_(vec![root.clone(), c.one()]), &c.int(2));
            let expanded = c.add_(vec![
                s[4].clone(),
                s[5].clone(),
                c.mul_(vec![c.int(2), root]),
                c.one(),
            ]);
            (square, expanded)
        }));
        assert!(equal(|c, s| {
            let i = c.special(Special::ImaginaryUnit);
            let square = c.pow_(&c.add_(vec![i.clone(), s[4].clone()]), &c.int(2));
            let expanded = c.add_(vec![
                c.int(-1),
                c.mul_(vec![c.int(2), i, s[4].clone()]),
                c.pow_(&s[4], &c.int(2)),
            ]);
            (square, expanded)
        }));
        assert!(!equal(|c, _| (c.int(2).sqrt(), c.int(3).sqrt())));
        assert!(!equal(|_, s| (s[4].sqrt(), s[5].sqrt())));
    }

    #[test]
    fn other_forms_are_left_to_the_exact_solver() {
        assert!(equal(|c, s| (c.mf(Func::Exp, &s[4]), c.one())));
        assert!(equal(|c, s| (c.pow_(&s[4], &s[5]), c.one())));
    }
}
