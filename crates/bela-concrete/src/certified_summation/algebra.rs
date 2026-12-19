use std::sync::Arc;

use num_rational::BigRational;
use bela_core::{Context, Expr, Node, number::Integer};
use bela_polys::{
    domain::{Coef, Dom},
    rings::{Gen, PolyRing, SPoly},
};

use super::Failure;

pub(super) type Q = BigRational;
pub(super) type P = SPoly;
pub(super) type Answer<T> = std::result::Result<T, Failure>;

pub(super) fn rational(e: &Expr) -> Option<Q> {
    e.as_number()?
        .to_big_rational()
        .filter(|q| q.numer().bits() <= 8192 && q.denom().bits() <= 8192)
        .map(|q| q.reduced())
}

pub(super) fn integer(e: &Expr) -> Option<i64> {
    let (a, b) = e.as_number()?.as_fraction()?;
    (b.is_one()).then(|| a.to_i64()).flatten()
}

pub(super) fn int(n: i64) -> Q {
    Q::from_integer(n.into())
}

pub(super) fn scalar(c: &Coef) -> &Q {
    let Coef::Rat(q) = c else {
        unreachable!("QQ polynomial")
    };
    q
}

pub(super) fn to_expr(cx: &Context, q: &Q) -> Expr {
    cx.rational(
        Integer::from_big(q.numer().clone()),
        Integer::from_big(q.denom().clone()),
    )
    .expect("nonzero rational denominator")
}

pub(super) struct Ring<'a> {
    pub(super) ring: Arc<PolyRing>,
    vars: &'a [&'a Expr],
}

impl<'a> Ring<'a> {
    pub(super) fn new(vars: &'a [&'a Expr]) -> Self {
        Self {
            ring: PolyRing::new(
                (0..vars.len())
                    .map(|i| Gen::named(&format!("x{i}")))
                    .collect(),
                Dom::QQ,
            ),
            vars,
        }
    }
    pub(super) fn zero(&self) -> P {
        P::zero(&self.ring)
    }
    pub(super) fn one(&self) -> P {
        P::one(&self.ring)
    }
    pub(super) fn ground(&self, q: Q) -> P {
        P::ground(&self.ring, Coef::Rat(q))
    }
    pub(super) fn var(&self, i: usize) -> P {
        P::generator(&self.ring, i)
    }

    pub(super) fn parse(&self, e: &Expr) -> Answer<P> {
        self.read(e, &mut 768, 0)
    }

    fn read(&self, e: &Expr, fuel: &mut usize, depth: usize) -> Answer<P> {
        *fuel = fuel.checked_sub(1).ok_or(Failure::Budget)?;
        if depth >= 48 {
            return Err(Failure::Budget);
        }
        if let Some(i) = self.vars.iter().position(|x| *x == e) {
            return Ok(self.var(i));
        }
        if let Some(q) = rational(e) {
            return Ok(self.ground(q));
        }
        match e.node() {
            Node::Add(args) | Node::Mul(args) => {
                let add = matches!(e.node(), Node::Add(_));
                let mut result = if add { self.zero() } else { self.one() };
                for arg in args {
                    let x = self.read(arg, fuel, depth + 1)?;
                    result = if add {
                        result.add(&x)
                    } else {
                        self.product(&result, &x)?
                    };
                    self.bound(&result)?;
                }
                Ok(result)
            }
            Node::Pow([a, b]) => {
                let exp = integer(b)
                    .filter(|&v| (0..=64).contains(&v))
                    .ok_or(Failure::Domain)?;
                let a = self.read(a, fuel, depth + 1)?;
                let mut p = self.one();
                for _ in 0..exp {
                    p = self.product(&p, &a)?;
                }
                Ok(p)
            }
            _ => Err(Failure::Domain),
        }
    }

    pub(super) fn product(&self, a: &P, b: &P) -> Answer<P> {
        if a.terms.len().saturating_mul(b.terms.len()) > 100_000
            || (0..self.vars.len()).any(|i| a.degree(i) + b.degree(i) > 64)
        {
            return Err(Failure::Budget);
        }
        let p = a.mul(b);
        self.bound(&p)?;
        Ok(p)
    }

    pub(super) fn bound(&self, p: &P) -> Answer<()> {
        if p.terms.len() > 1500
            || p.terms.iter().any(|(_, c)| {
                let q = scalar(c);
                q.numer().bits() > 8192 || q.denom().bits() > 8192
            })
        {
            return Err(Failure::Budget);
        }
        Ok(())
    }

    pub(super) fn expr(&self, cx: &Context, p: &P) -> Expr {
        cx.add_(
            p.terms
                .iter()
                .map(|(powers, c)| {
                    let mut prod = vec![to_expr(cx, scalar(c))];
                    prod.extend(
                        self.vars
                            .iter()
                            .zip(powers)
                            .filter(|(_, d)| **d != 0)
                            .map(|(x, d)| cx.pow_(x, &cx.int(*d as i64))),
                    );
                    cx.mul_(prod)
                })
                .collect(),
        )
    }

    pub(super) fn shift(&self, p: &P, var: usize, delta: i64) -> P {
        p.compose_many(&[(var, self.var(var).add(&self.ground(int(delta))))])
    }
}
