//! Exact, bounded normalization for Rubi's SimplifyIntegrand utility.
//!
//! The upstream utility simplifies and normalizes, not a zero-test predicate.
//! This implementation handles Laurent polynomials without expanding coefficient
//! expressions, splitting fractional powers, or moving logarithmic branches.
//! Other integrands retain their exact original representation.
use std::collections::BTreeMap;

use bela_core::{Context, Expr, Integer, Node};
use num_bigint::BigInt;
use num_traits::{One, ToPrimitive, Zero};

use crate::{
    Fail,
    eval::{free_of, int_of},
};

type Polynomial = BTreeMap<BigInt, Expr>;
const MAX_TERMS: usize = 256;
const MAX_WORK: usize = 16_384;

struct Normalizer<'a> {
    c: &'a Context,
    x: &'a Expr,
    work: usize,
}

impl Normalizer<'_> {
    fn spend(&mut self, amount: usize) -> bool {
        self.work = self.work.saturating_add(amount);
        self.work <= MAX_WORK
    }

    fn insert(&self, p: &mut Polynomial, degree: BigInt, value: Expr) -> Result<(), Fail> {
        let value = match p.remove(&degree) {
            Some(previous) => self.c.add(vec![previous, value]).map_err(Fail::Engine)?,
            None => value,
        };
        if !value.is_zero() {
            p.insert(degree, value);
        }
        Ok(())
    }

    fn multiply(&mut self, a: &Polynomial, b: &Polynomial) -> Result<Option<Polynomial>, Fail> {
        if !self.spend(a.len().saturating_mul(b.len())) {
            return Ok(None);
        }
        let mut out = Polynomial::new();
        for (i, u) in a {
            for (j, v) in b {
                let product = self
                    .c
                    .mul(vec![u.clone(), v.clone()])
                    .map_err(Fail::Engine)?;
                self.insert(&mut out, i + j, product)?;
                if out.len() > MAX_TERMS {
                    return Ok(None);
                }
            }
        }
        Ok(Some(out))
    }

    fn polynomial(&mut self, u: &Expr, depth: usize) -> Result<Option<Polynomial>, Fail> {
        if depth > 64 || !self.spend(1) {
            return Ok(None);
        }
        if free_of(u, self.x) {
            return Ok(Some(BTreeMap::from([(BigInt::zero(), u.clone())])));
        }
        if u == self.x {
            return Ok(Some(BTreeMap::from([(BigInt::one(), self.c.one())])));
        }
        match u.node() {
            Node::Pow([base, exponent]) if base == self.x => {
                Ok(int_of(exponent).map(|degree| BTreeMap::from([(degree, self.c.one())])))
            }
            Node::Add(terms) => {
                let mut out = Polynomial::new();
                for term in terms.iter() {
                    let Some(p) = self.polynomial(term, depth + 1)? else {
                        return Ok(None);
                    };
                    if !self.spend(p.len()) {
                        return Ok(None);
                    }
                    for (degree, coefficient) in p {
                        self.insert(&mut out, degree, coefficient)?;
                        if out.len() > MAX_TERMS {
                            return Ok(None);
                        }
                    }
                }
                Ok(Some(out))
            }
            Node::Mul(factors) => {
                let mut out = BTreeMap::from([(BigInt::zero(), self.c.one())]);
                for factor in factors.iter() {
                    let Some(p) = self.polynomial(factor, depth + 1)? else {
                        return Ok(None);
                    };
                    let Some(product) = self.multiply(&out, &p)? else {
                        return Ok(None);
                    };
                    out = product;
                }
                Ok(Some(out))
            }
            Node::Pow([base, exponent]) => {
                let Some(n) = int_of(exponent)
                    .and_then(|n| n.to_u32())
                    .filter(|n| *n <= 12)
                else {
                    return Ok(None);
                };
                let Some(p) = self.polynomial(base, depth + 1)? else {
                    return Ok(None);
                };
                let mut out = BTreeMap::from([(BigInt::zero(), self.c.one())]);
                for _ in 0..n {
                    let Some(product) = self.multiply(&out, &p)? else {
                        return Ok(None);
                    };
                    out = product;
                }
                Ok(Some(out))
            }
            _ => Ok(None),
        }
    }
}

pub(crate) fn simplify_integrand(c: &Context, u: &Expr, x: &Expr) -> Result<Expr, Fail> {
    if !matches!(x.node(), Node::Symbol(_)) {
        return Err(Fail::Unsupported(
            "SimplifyIntegrand variable is not a symbol".into(),
        ));
    }
    // Collecting powers moves coefficients past the integration variable.
    // Only perform scalar Laurent-ring operations when commutativity is known.
    if u.maybe_nc() || x.maybe_nc() {
        return Ok(u.clone());
    }
    let mut normalizer = Normalizer { c, x, work: 0 };
    let Some(p) = normalizer.polynomial(u, 0)? else {
        return Ok(u.clone());
    };
    let mut terms = Vec::with_capacity(p.len());
    for (degree, coefficient) in p {
        let power = c
            .pow(x, &c.integer(Integer::from(degree)))
            .map_err(Fail::Engine)?;
        terms.push(c.mul(vec![coefficient, power]).map_err(Fail::Engine)?);
    }
    c.add(terms).map_err(Fail::Engine)
}

#[cfg(test)]
mod tests {
    use super::*;
    use bela_parsing::sympy::parse_expr;

    #[test]
    fn laurent_normalization_is_exact_and_collects_monomials() {
        let c = Context::new();
        let x = c.symbol("x");
        for (source, expected) in [
            ("(d*x+e*x**2/2)/x", "d+e*x/2"),
            ("(x**2+2*x+1)/x", "x+2+1/x"),
            ("(1+x)**3/x**2", "x+3+3/x+1/x**2"),
            ("(a+b)*(x+1)/x", "(a+b)+(a+b)/x"),
        ] {
            let u = parse_expr(&c, source).unwrap();
            let actual = simplify_integrand(&c, &u, &x).unwrap();
            let expected = parse_expr(&c, expected).unwrap();
            assert_eq!(actual, expected, "{source}");
            let residual = c.sub(&actual, &u).unwrap();
            assert!(
                c.expand(&residual).unwrap().is_zero(),
                "{source}: {residual}"
            );
        }
    }

    #[test]
    fn normalization_never_reorders_noncommutative_factors() {
        use bela_core::assume::Fact;
        let c = Context::new();
        let x = c.symbol_with("x", &[(Fact::Commutative, false)]).unwrap();
        let a = c.symbol_with("a", &[(Fact::Commutative, false)]).unwrap();
        let u = c.mul(vec![x.clone(), a.clone()]).unwrap();
        assert_eq!(simplify_integrand(&c, &u, &x).unwrap(), u);
        let x = c.symbol("scalar_x");
        let u = c
            .mul(vec![a, c.add(vec![x.clone(), c.one()]).unwrap()])
            .unwrap();
        assert_eq!(simplify_integrand(&c, &u, &x).unwrap(), u);
    }

    #[test]
    fn normalization_preserves_branches_poles_and_large_coefficients() {
        let c = Context::new();
        let x = c.symbol("x");
        for source in [
            "sqrt(x**2)/x",
            "sqrt(-x)*sqrt(x)",
            "log(x**2)",
            "log(x)+log(-x)",
            "1/(x+1)",
            "(x+1)**1000",
            "(a+b)**10000*(x+1)",
        ] {
            let u = parse_expr(&c, source).unwrap();
            let actual = simplify_integrand(&c, &u, &x).unwrap();
            if source == "(a+b)**10000*(x+1)" {
                assert!(format!("{actual}").len() < 200);
            } else {
                assert_eq!(actual, u, "{source}");
            }
        }
    }
}
