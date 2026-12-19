use std::collections::{BTreeMap, btree_map::Entry};

use num_rational::BigRational as Q;
use num_traits::{One, Zero};
use bela_core::{Expr, Node, Number, assume::Fact};

use crate::{Point, exponent};

// Sparse, exact coefficient maps. The keys share a private symbol/atom table
// between the two operands. Entire functions are opaque indeterminates:
// identical maps imply equality, but different maps need not imply inequality.
type Term = Vec<(usize, u32)>;
pub(crate) type Poly = BTreeMap<Term, Q>;
const BUDGET: &str = "normalization budget exhausted";

pub(crate) struct Normalizer {
    atoms: Vec<Expr>,
    fuel: usize,
    trig: bool,
}

impl Default for Normalizer {
    fn default() -> Self {
        Self {
            atoms: vec![],
            fuel: 100_000,
            trig: false,
        }
    }
}

impl Normalizer {
    fn insert(&mut self, p: &mut Poly, key: Term, value: Q) -> Result<(), &'static str> {
        self.fuel = self.fuel.checked_sub(1).ok_or(BUDGET)?;
        if value.is_zero() {
            return Ok(());
        }
        match p.entry(key) {
            Entry::Vacant(e) => {
                e.insert(value);
            }
            Entry::Occupied(mut e) => {
                *e.get_mut() += value;
                if e.get().is_zero() {
                    e.remove();
                } else if e.get().numer().bits().max(e.get().denom().bits()) > 8192 {
                    return Err(BUDGET);
                }
            }
        }
        if p.len() > 2048 {
            return Err(BUDGET);
        }
        Ok(())
    }

    fn mul(&mut self, p: &Poly, q: &Poly) -> Result<Poly, &'static str> {
        let mut out = Poly::new();
        for (a, x) in p {
            for (b, y) in q {
                let mut powers: BTreeMap<_, _> = a.iter().copied().collect();
                for &(i, n) in b {
                    *powers.entry(i).or_default() += n;
                }
                if powers.values().copied().sum::<u32>() > 128 {
                    return Err(BUDGET);
                }
                let coeff = x * y;
                if coeff.numer().bits().max(coeff.denom().bits()) > 8192 {
                    return Err(BUDGET);
                }
                self.insert(&mut out, powers.into_iter().collect(), coeff)?;
            }
        }
        Ok(out)
    }

    pub(crate) fn univariate<const N: usize>(
        &mut self,
        roots: [&Expr; N],
    ) -> Result<([Vec<Q>; N], bool), &'static str> {
        let mut out = std::array::from_fn(|_| Vec::new());
        for (e, coefficients) in roots.into_iter().zip(&mut out) {
            let p = self.normal(e)?;
            if self.atoms.len() > 1
                || self
                    .atoms
                    .iter()
                    .any(|a| !matches!(a.node(), Node::Symbol(_)))
            {
                return Ok((out, false));
            }
            for (term, coefficient) in p {
                let n = term.first().map_or(0, |(_, n)| *n as usize);
                if coefficients.len() <= n {
                    coefficients.resize(n + 1, Q::zero());
                }
                coefficients[n] = coefficient;
            }
        }
        Ok((out, true))
    }

    fn normal(&mut self, e: &Expr) -> Result<Poly, &'static str> {
        let one = || Poly::from([(vec![], Q::one())]);
        match e.node() {
            Node::Number(n) => {
                let mut p = Poly::new();
                self.insert(
                    &mut p,
                    vec![],
                    n.to_big_rational().expect("admissible number"),
                )?;
                Ok(p)
            }
            Node::Symbol(_) | Node::Func(..) | Node::Special(_) => {
                let i = self.atoms.iter().position(|a| a == e).unwrap_or_else(|| {
                    self.atoms.push(e.clone());
                    self.atoms.len() - 1
                });
                Ok(Poly::from([(vec![(i, 1)], Q::one())]))
            }
            Node::Add(args) => {
                let mut p = Poly::new();
                for arg in args.iter() {
                    for (k, v) in self.normal(arg)? {
                        self.insert(&mut p, k, v)?;
                    }
                }
                Ok(p)
            }
            Node::Mul(args) => {
                let mut p = one();
                for arg in args.iter() {
                    let q = self.normal(arg)?;
                    p = self.mul(&p, &q)?;
                }
                Ok(p)
            }
            Node::Pow([base, exp]) => {
                if self.trig
                    && exponent(exp) == Some(2)
                    && let Node::Func(bela_core::Func::Cos, args) = base.node()
                    && args.len() == 1
                {
                    let sin = base
                        .context()
                        .intern(Node::Func(bela_core::Func::Sin, args.clone()));
                    let p = self.normal(&sin)?;
                    let mut q = self.mul(&p, &p)?;
                    for v in q.values_mut() {
                        *v = -v.clone();
                    }
                    self.insert(&mut q, vec![], Q::one())?;
                    return Ok(q);
                }
                let mut b = self.normal(base)?;
                let mut n = exponent(exp).expect("admissible exponent");
                let mut p = one();
                while n != 0 {
                    if n & 1 != 0 {
                        p = self.mul(&p, &b)?;
                    }
                    n >>= 1;
                    if n != 0 {
                        b = self.mul(&b, &b)?;
                    }
                }
                Ok(p)
            }
            _ => unreachable!("admissibility checked before normalization"),
        }
    }

    pub(crate) fn with_trig() -> Self {
        Self {
            trig: true,
            ..Self::default()
        }
    }

    pub(crate) fn pair(&mut self, left: &Expr, right: &Expr) -> Result<(Poly, Poly), &'static str> {
        Ok((self.normal(left)?, self.normal(right)?))
    }

    pub(crate) fn witness(&self, left: &Expr, a: &Poly, b: &Poly) -> Option<Point> {
        // Only unrestricted scalar symbols admit this deterministic integer
        // grid. Never invent assignments for formal function atoms.
        if self.atoms.len() > 16
            || !self.atoms.iter().all(|x| {
                matches!(x.node(), Node::Symbol(s) if s.custom_assumptions().is_empty() && s.subclass().is_none() && !s.is_wild() && !s.is_wild_function()
                && s.given().iter().all(|fact| *fact == (Fact::Commutative, true)))
            })
        {
            return None;
        }
        fn eval(p: &Poly, at: &[i64]) -> Q {
            p.iter()
                .map(|(k, c)| {
                    k.iter().fold(c.clone(), |v, &(i, n)| {
                        v * Q::from_integer(at[i].into()).pow(n as i32)
                    })
                })
                .sum()
        }
        let mut seed = 1729_u64;
        let ctx = left.context();
        for j in 0..32 {
            let at: Vec<_> = self
                .atoms
                .iter()
                .map(|_| {
                    seed = seed.wrapping_mul(6364136223846793005).wrapping_add(1);
                    if j < 3 {
                        j - 1
                    } else {
                        ((seed >> 32) % 251) as i64 - 125
                    }
                })
                .collect();
            let (av, bv) = (eval(a, &at), eval(b, &at));
            if av != bv {
                return Some(Point {
                    substitutions: self
                        .atoms
                        .iter()
                        .cloned()
                        .zip(at.into_iter().map(|v| ctx.integer(v)))
                        .collect(),
                    left: ctx.intern(Node::Number(Number::from_big_rational(av))),
                    right: ctx.intern(Node::Number(Number::from_big_rational(bv))),
                    bits: None,
                    bounds: None,
                });
            }
        }
        None
    }
}

/// The bounded exact-rational univariate fragment used at the factor and
/// pilot boundary. Outside the fragment is not itself a budget error.
#[derive(Clone, Copy, Eq, PartialEq)]
pub enum PolynomialAdmission {
    Budget,
    OutsideDomain,
}

pub const POLYNOMIAL_ADMISSION_BITS: u64 = 1024;

pub fn polynomial_bounds(
    e: &Expr,
    symbol: &mut Option<Expr>,
    fuel: &mut usize,
    max_degree: u32,
) -> Result<(u32, u64), PolynomialAdmission> {
    use bela_core::Node;
    *fuel = fuel.checked_sub(1).ok_or(PolynomialAdmission::Budget)?;
    let result = match e.node() {
        Node::Number(n) => {
            let r = n
                .to_big_rational()
                .ok_or(PolynomialAdmission::OutsideDomain)?;
            (0, r.numer().bits().max(r.denom().bits()).max(1))
        }
        Node::Symbol(_) if bela_core::assume::commutes(e) => {
            if symbol.as_ref().is_some_and(|s| s != e) {
                return Err(PolynomialAdmission::OutsideDomain);
            }
            *symbol = Some(e.clone());
            (1, 1)
        }
        Node::Add(args) | Node::Mul(args) => {
            let sum = matches!(e.node(), Node::Add(_));
            let mut degree: u32 = 0;
            let mut bits: u64 = 0;
            for a in args.iter() {
                let (d, b) = polynomial_bounds(a, symbol, fuel, max_degree)?;
                degree = if sum {
                    degree.max(d)
                } else {
                    degree.saturating_add(d)
                };
                // Conservative bound for exact rational arithmetic, including
                // denominators and coefficient growth during expansion.
                bits = bits.saturating_add(b + 5);
            }
            (degree, bits)
        }
        Node::Pow([base, exponent]) => {
            let n = exponent
                .as_number()
                .and_then(|n| n.as_integer())
                .and_then(|n| n.to_i64())
                .ok_or(PolynomialAdmission::OutsideDomain)?;
            if n <= 0 {
                return Err(PolynomialAdmission::OutsideDomain);
            }
            let n = u32::try_from(n).map_err(|_| PolynomialAdmission::Budget)?;
            let (d, b) = polynomial_bounds(base, symbol, fuel, max_degree)?;
            (d.saturating_mul(n), (b + 5).saturating_mul(n.into()))
        }
        _ => return Err(PolynomialAdmission::OutsideDomain),
    };
    if result.0 > max_degree || result.1 > POLYNOMIAL_ADMISSION_BITS {
        Err(PolynomialAdmission::Budget)
    } else {
        Ok(result)
    }
}
