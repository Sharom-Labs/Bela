//! Exact univariate rational rewrite proofs on the input's defined domain.
//! Denominators are intentionally not reduced while reading the input.
use crate::{Verdict, gcd::div_rem, local, poly_cert::multiply};
use num_rational::BigRational as Q;
use num_traits::{One, Zero};
use bela_core::{Expr, Node};

#[derive(Clone, Copy, Debug)]
pub enum RationalClaim {
    Cancel,
    Apart,
    Together,
    FactorTerms,
}

type Poly = Vec<Q>;
#[derive(Clone)]
struct Fraction {
    n: Poly,
    d: Poly,
}
const MAX_LEN: usize = 9;
fn one() -> Poly {
    vec![Q::one()]
}
fn mul(a: &[Q], b: &[Q], fuel: &mut usize, max: usize) -> Option<Poly> {
    if a.is_empty() || b.is_empty() {
        return Some(vec![]);
    }
    if a.len() + b.len() - 1 > max {
        return None;
    }
    multiply(a, b, fuel)
}
fn add(mut a: Poly, b: Poly) -> Option<Poly> {
    a.resize(a.len().max(b.len()), Q::zero());
    for (a, b) in a.iter_mut().zip(b) {
        *a += b;
        if a.numer().bits().max(a.denom().bits()) > 4096 {
            return None;
        }
    }
    while a.last().is_some_and(Zero::is_zero) {
        a.pop();
    }
    Some(a)
}
impl Fraction {
    fn polynomial(n: Poly) -> Self {
        Self { n, d: one() }
    }
    fn mul(&self, r: &Self, fuel: &mut usize) -> Option<Self> {
        Some(Self {
            n: mul(&self.n, &r.n, fuel, MAX_LEN)?,
            d: mul(&self.d, &r.d, fuel, MAX_LEN)?,
        })
    }
    fn add(self, r: Self, fuel: &mut usize) -> Option<Self> {
        Some(Self {
            n: add(
                mul(&self.n, &r.d, fuel, MAX_LEN)?,
                mul(&r.n, &self.d, fuel, MAX_LEN)?,
            )?,
            d: mul(&self.d, &r.d, fuel, MAX_LEN)?,
        })
    }
}
fn read(e: &Expr, x: &mut Option<Expr>, fuel: &mut usize, depth: u32) -> Option<Fraction> {
    *fuel = fuel.checked_sub(1)?;
    if depth > 24 {
        return None;
    }
    Some(match e.node() {
        Node::Number(_) => {
            let q = local::rational(e)?;
            Fraction::polynomial(if q.is_zero() { vec![] } else { vec![q] })
        }
        Node::Symbol(_) => {
            if &*x.get_or_insert_with(|| e.clone()) != e {
                return None;
            }
            Fraction::polynomial(vec![Q::zero(), Q::one()])
        }
        Node::Add(args) => {
            let mut result = Fraction::polynomial(vec![]);
            for a in args.iter() {
                result = result.add(read(a, x, fuel, depth + 1)?, fuel)?;
            }
            result
        }
        Node::Mul(args) => {
            let mut result = Fraction::polynomial(one());
            for a in args.iter() {
                result = result.mul(&read(a, x, fuel, depth + 1)?, fuel)?;
            }
            result
        }
        Node::Pow([base, n]) => {
            let n = n.as_number()?.as_integer()?.to_i64()?;
            if n == 0 || !(-8..=8).contains(&n) {
                return None;
            }
            let mut f = read(base, x, fuel, depth + 1)?;
            if n < 0 {
                // Admitting inversion of a fraction would erase its old holes.
                if f.d != one() || f.n.is_empty() {
                    return None;
                }
                std::mem::swap(&mut f.n, &mut f.d);
            }
            let mut result = Fraction::polynomial(one());
            for _ in 0..n.unsigned_abs() {
                result = result.mul(&f, fuel)?;
            }
            result
        }
        _ => return None,
    })
}
fn gcd(mut a: Poly, mut b: Poly, fuel: &mut usize) -> Option<Poly> {
    while !b.is_empty() {
        let (_, r) = div_rem(a, &b, fuel)?;
        a = b;
        b = r;
    }
    Some(a)
}

// A polynomial, or a single fraction with polynomial numerator whose
// reciprocals appear only as outer multiplication factors.
fn single_fraction(e: &Expr, x: &mut Option<Expr>, fuel: &mut usize) -> Option<()> {
    let factors = match e.node() {
        Node::Mul(f) => &**f,
        _ => std::slice::from_ref(e),
    };
    for factor in factors {
        if let Node::Pow([base, exp]) = factor.node()
            && exp.as_number()?.as_integer()?.to_i64()? < 0
        {
            if read(base, x, fuel, 0)?.d != one() {
                return None;
            }
        } else if read(factor, x, fuel, 0)?.d != one() {
            return None;
        }
    }
    Some(())
}

fn partial_fractions(e: &Expr, x: &mut Option<Expr>, fuel: &mut usize) -> Option<()> {
    let terms = match e.node() {
        Node::Add(t) => &**t,
        _ => std::slice::from_ref(e),
    };
    let mut seen = std::collections::BTreeSet::new();
    for t in terms {
        single_fraction(t, x, fuel)?;
        let f = read(t, x, fuel, 0)?;
        if f.d.len() <= 1 {
            continue;
        }
        // Admit the complete linear-pole fragment, including repeated poles.
        // The derivative gcd must leave exactly one linear factor.
        let derivative =
            f.d.iter()
                .enumerate()
                .skip(1)
                .map(|(i, c)| c * Q::from_integer(i.into()))
                .collect();
        let g = gcd(f.d.clone(), derivative, fuel)?;
        let (linear, remainder) = div_rem(f.d.clone(), &g, fuel)?;
        if linear.len() != 2
            || !remainder.is_empty()
            || f.n.len() != 1
            || !seen.insert((-&linear[0] / &linear[1], f.d.len() - 1))
        {
            return None;
        }
    }
    Some(())
}

fn check(op: RationalClaim, args: &[&Expr], candidate: &Expr) -> Option<Verdict> {
    let (input, mut x) = match (op, args) {
        (RationalClaim::Apart, [a, x]) if matches!(x.node(), Node::Symbol(_)) => {
            (*a, Some((*x).clone()))
        }
        (RationalClaim::Cancel | RationalClaim::Together | RationalClaim::FactorTerms, [a]) => {
            (*a, None)
        }
        _ => return None,
    };
    if args.iter().any(|a| !a.same_context(candidate)) {
        return None;
    }
    let mut fuel = 16384;
    let a = read(input, &mut x, &mut fuel, 0)?;
    let b = read(candidate, &mut x, &mut fuel, 0)?;
    // Every candidate denominator root must already be an input hole.
    // gcd removal tests support inclusion without computing roots.
    let mut remaining = b.d.clone();
    while remaining.len() > 1 {
        let g = gcd(a.d.clone(), remaining.clone(), &mut fuel)?;
        if g.len() <= 1 {
            return None;
        }
        let (q, r) = div_rem(remaining, &g, &mut fuel)?;
        if !r.is_empty() {
            return None;
        }
        remaining = q;
    }
    let left = mul(&a.n, &b.d, &mut fuel, 17)?;
    let right = mul(&b.n, &a.d, &mut fuel, 17)?;
    const METHOD: &str = "exact cross-product and no new denominator roots";
    let zero = Q::zero();
    for j in 0..left.len().max(right.len()) {
        let l = left.get(j).unwrap_or(&zero);
        let r = right.get(j).unwrap_or(&zero);
        if l != r {
            return Some(local::equal(candidate, l.clone(), r.clone(), METHOD));
        }
    }
    match op {
        RationalClaim::Cancel => {
            single_fraction(candidate, &mut x, &mut fuel)?;
            if gcd(b.n, b.d, &mut fuel)?.len() != 1 {
                return None;
            }
        }
        RationalClaim::Together => single_fraction(candidate, &mut x, &mut fuel)?,
        RationalClaim::Apart => partial_fractions(candidate, &mut x, &mut fuel)?,
        RationalClaim::FactorTerms => (),
    }
    Some(Verdict::ProvenByExactCheck { method: METHOD })
}

pub fn check_rational_rewrite(op: RationalClaim, args: &[&Expr], candidate: &Expr) -> Verdict {
    check(op, args, candidate).unwrap_or(Verdict::Unknown {
        reason: "unsupported bounded rational rewrite or candidate domain",
    })
}

#[cfg(test)]
#[path = "typed_rational/tests.rs"]
mod tests;
