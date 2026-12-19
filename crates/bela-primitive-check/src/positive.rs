//! Exact normal form on the full declared chart x>0. Put u=sqrt(a*x+b).
//! The whitelist denotes Laurent polynomials in a strictly positive u. No
//! analytic continuation, endpoints or unchecked zero-equivalence are used.
use crate::polynomial::int;
use num_rational::BigRational as Q;
use std::collections::BTreeMap;
use bela_core::{Expr, Node, assume::Fact};

type Poly = BTreeMap<i32, Q>;

pub fn chart<'a>(x: &Expr, f: &'a Expr) -> Option<(&'a Expr, i64, i64)> {
    let Node::Pow([base, exp]) = f.node() else {
        return None;
    };
    let Node::Symbol(s) = x.node() else {
        return None;
    };
    if s.name().len() > 64
        || s.name_repr().is_some()
        || s.given() != [(Fact::Positive, true)]
        || x.context()
            .symbol_with(s.name(), &[(Fact::Positive, true)])
            .ok()
            .as_ref()
            != Some(x)
    {
        return None;
    }
    if !matches!(
        twice(exp)?,
        -8 | -6 | -5 | -4 | -3 | -1 | 1 | 3 | 4 | 5 | 6 | 8 | 10
    ) {
        return None;
    }
    if base == x {
        return Some((base, 1, 0));
    }
    let Node::Add(parts) = base.node() else {
        return None;
    };
    let [left, right] = parts.as_ref() else {
        return None;
    };
    for (constant, linear) in [(left, right), (right, left)] {
        let Some(b) = int(constant).filter(|b| (1..=8).contains(b)) else {
            continue;
        };
        if linear == x {
            return Some((base, 1, b));
        }
        if let Node::Mul(factors) = linear.node()
            && let [l, r] = factors.as_ref()
        {
            for (k, var) in [(l, r), (r, l)] {
                if var == x
                    && let Some(a) = int(k).filter(|a| (1..=8).contains(a))
                {
                    return Some((base, a, b));
                }
            }
        }
    }
    None
}

fn twice(e: &Expr) -> Option<i32> {
    let (p, q) = e.as_number()?.as_fraction()?;
    let p = i32::try_from(p.to_i64()?).ok()?;
    let q = q.to_i64()?;
    match q {
        1 => p.checked_mul(2),
        2 => Some(p),
        _ => None,
    }
}

fn add(out: &mut Poly, k: i32, v: Q) -> Option<()> {
    if !(-24..=24).contains(&k) {
        return None;
    }
    let sum = out.entry(k).or_default();
    *sum += v;
    if sum.numer().bits().max(sum.denom().bits()) > 128 {
        return None;
    }
    if *sum == Q::default() {
        out.remove(&k);
    }
    Some(())
}

fn constant(n: i64) -> Poly {
    BTreeMap::from([(0, Q::from_integer(n.into()))])
}

#[derive(Clone, Copy)]
struct Normal<'a> {
    x: &'a Expr,
    base: &'a Expr,
    a: i64,
    b: i64,
    fuel: usize,
}

impl Normal<'_> {
    fn mul(&mut self, left: &Poly, right: &Poly) -> Option<Poly> {
        self.fuel = self.fuel.checked_sub(left.len() * right.len())?;
        let mut out = Poly::new();
        for (i, a) in left {
            for (j, b) in right {
                add(&mut out, i + j, a * b)?;
            }
        }
        Some(out)
    }
    fn read(&mut self, e: &Expr, depth: usize) -> Option<Poly> {
        self.fuel = self.fuel.checked_sub(1)?;
        if depth > 12 {
            return None;
        }
        // `base` itself has already passed the raw affine grammar.
        if e == self.base {
            return Some(BTreeMap::from([(2, Q::from_integer(1.into()))]));
        }
        if e == self.x {
            let mut p = BTreeMap::from([(2, Q::new(1.into(), self.a.into()))]);
            if self.b != 0 {
                p.insert(0, Q::new((-self.b).into(), self.a.into()));
            }
            return Some(p);
        }
        match e.node() {
            Node::Number(n) => {
                let (p, q) = n.as_fraction()?;
                let (p, q) = (p.to_i64()?, q.to_i64()?);
                if p.unsigned_abs() > 4_194_304 || !(1..=1024).contains(&q) {
                    return None;
                }
                Some(if p == 0 {
                    Poly::new()
                } else {
                    BTreeMap::from([(0, Q::new(p.into(), q.into()))])
                })
            }
            Node::Add(xs) => {
                let mut out = Poly::new();
                for item in xs.iter() {
                    for (k, v) in self.read(item, depth + 1)? {
                        add(&mut out, k, v)?;
                    }
                }
                Some(out)
            }
            Node::Mul(xs) => {
                let mut out = constant(1);
                for item in xs.iter() {
                    let tmp = self.read(item, depth + 1)?;
                    out = self.mul(&out, &tmp)?;
                }
                Some(out)
            }
            Node::Pow([base, exp]) if base == self.base => {
                let k = twice(exp)?;
                if !(-24..=24).contains(&k) {
                    return None;
                }
                Some(BTreeMap::from([(k, Q::from_integer(1.into()))]))
            }
            Node::Pow([base, exp]) => {
                let n = int(exp)?;
                if !(1..=6).contains(&n) {
                    return None;
                }
                let b = self.read(base, depth + 1)?;
                let mut out = constant(1);
                for _ in 0..n {
                    out = self.mul(&out, &b)?;
                }
                Some(out)
            }
            _ => None,
        }
    }
}

/// Invocation-local chart and target normal form, reused for both proofs.
pub struct Target<'a> {
    normal: Normal<'a>,
    integrand: Poly,
}

impl<'a> Target<'a> {
    pub fn compile(f: &'a Expr, x: &'a Expr) -> Option<Self> {
        let (base, a, b) = chart(x, f)?;
        let mut normal = Normal {
            x,
            base,
            a,
            b,
            fuel: 4096,
        };
        let integrand = normal.read(f, 0)?;
        Some(Self { normal, integrand })
    }

    pub fn check(&self, candidate: &Expr) -> Option<bool> {
        // Each proof gets the same remaining allowance; strict cannot lend
        // unused fuel to a candidate or poison its budget.
        let mut normal = self.normal;
        let raw = normal.read(candidate, 0)?;
        let derivative: Poly = raw
            .into_iter()
            .filter(|(k, _)| *k != 0)
            .map(|(k, v)| {
                (
                    k - 2,
                    v * Q::new((i64::from(k) * normal.a).into(), 2.into()),
                )
            })
            .collect();
        Some(self.integrand == derivative)
    }
}

pub fn verdict(f: &Expr, x: &Expr, candidate: &Expr) -> Option<bool> {
    Target::compile(f, x)?.check(candidate)
}
