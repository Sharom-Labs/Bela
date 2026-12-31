//! Exact sparse cancellation against a monomial denominator. Exponents
//! remain arbitrary-sized integers (SymPy's sparse monomials are Python
//! ints); neither dense coefficient arrays nor machine-sized polynomial
//! degrees are needed for this GCD.
#[allow(unused_imports)]
use crate::prelude::*;

use std::collections::BTreeMap;

use num_bigint::BigInt;
use num_integer::Integer as _;
use num_rational::BigRational;
use num_traits::{One, Zero};

use super::with_sparse_exponents;
use crate::expr::{Expr, Node};

type Monomial = BTreeMap<Expr, BigInt>;
type Polynomial = BTreeMap<Monomial, BigRational>;

/// `gcd(a, b)`, reducing the larger by the smaller first: `num-bigint`'s
/// binary GCD takes time quadratic in the larger size when the other is
/// small (a million-digit coefficient over 1 takes seconds).
fn gcd(a: &BigInt, b: &BigInt) -> BigInt {
    let (a, b) = if a.bits() < b.bits() { (b, a) } else { (a, b) };
    if b.is_zero() {
        return num_traits::Signed::abs(a);
    }
    b.gcd(&(a % b))
}

/// `a/b` in lowest terms with a positive denominator (`b != 0`).
fn reduced(a: BigInt, b: BigInt) -> BigRational {
    let g = gcd(&a, &b);
    let (mut a, mut b) = if g.is_one() { (a, b) } else { (a / &g, b / &g) };
    if num_traits::Signed::is_negative(&b) {
        a = -a;
        b = -b;
    }
    BigRational::new_raw(a, b)
}

/// `a + b` (exactly `num-rational`'s sum, with the faster GCD).
fn add(a: &BigRational, b: &BigRational) -> BigRational {
    if a.denom() == b.denom() {
        return reduced(a.numer() + b.numer(), a.denom().clone());
    }
    reduced(
        a.numer() * b.denom() + b.numer() * a.denom(),
        a.denom() * b.denom(),
    )
}

/// `a / b` for `b != 0` (exactly `num-rational`'s quotient).
fn div(a: &BigRational, b: &BigRational) -> BigRational {
    if b.is_one() {
        return a.clone();
    }
    reduced(a.numer() * b.denom(), a.denom() * b.numer())
}

fn accumulate(poly: &mut Polynomial, monomial: Monomial, coefficient: BigRational) {
    let value = poly.entry(monomial.clone()).or_default();
    *value = add(value, &coefficient);
    if value.is_zero() {
        poly.remove(&monomial);
    }
}

#[cfg(test)]
#[path = "cancel_monomial/tests.rs"]
mod tests;

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub trait PolyCancelMonomialContextInternal {
    /// `p` and `q` as QQ polynomials in the generators `sring` infers for
    /// both (the expanded terms' `decompose_power`ed factors: `x**(3/2)` is
    /// the cube of `x**(1/2)`, `exp(2*n*x)` the `2*n`-th power of
    /// `exp(x)`), with exponents of any size. `None` for other coefficient
    /// domains, non-commutative expressions and interval generators.
    fn polynomials(&self, p: &Expr, q: &Expr) -> Option<[Polynomial; 2]>;
    fn cancel_monomial_denominator(&self, p: &Expr, q: &Expr) -> Option<Expr>;
}

impl PolyCancelMonomialContextInternal for crate::Context {
    fn polynomials(&self, p: &Expr, q: &Expr) -> Option<[Polynomial; 2]> {
        let exprs = [self.expand_(p), self.expand_(q)];
        if self.poly_nc_exprs(&exprs).is_err() {
            return None;
        }
        let (reps, gens) =
            with_sparse_exponents(|| self.dicts_opts(&exprs, &crate::options::PolyOpts::default()))
                .ok()?;
        if gens.iter().any(|g| {
            crate::traverse::post_order(std::slice::from_ref(g))
                .iter()
                .any(|n| {
                    matches!(
                        n.node(),
                        Node::Compound(crate::expr::Compound::AccumBounds, _)
                            | Node::Func(crate::expr::Func::Piecewise, _)
                    )
                })
        }) {
            return None;
        }
        let mut polys = reps.into_iter().map(|rep| {
            let mut result = Polynomial::new();
            for (exponents, coefficient) in rep {
                crate::recursion::go_on().ok()?;
                let coefficient = match coefficient.as_number() {
                    Some(number) if number.is_exact() => number.to_big_rational()?,
                    _ => return None,
                };
                let monomial: Monomial = gens
                    .iter()
                    .zip(exponents)
                    .filter(|(_, e)| !e.is_zero())
                    .map(|(g, e)| (g.clone(), e.to_big()))
                    .collect();
                accumulate(&mut result, monomial, coefficient);
            }
            Some(result)
        });
        Some([polys.next()??, polys.next()??])
    }
    fn cancel_monomial_denominator(&self, p: &Expr, q: &Expr) -> Option<Expr> {
        let [numerator, denominator] = self.polynomials(p, q)?;
        if denominator.len() != 1 {
            return None;
        }
        let (den_monomial, den_coefficient) = denominator.into_iter().next()?;
        if numerator.is_empty() {
            return Some(self.zero());
        }
        let mut common = den_monomial.clone();
        for monomial in numerator.keys() {
            common.retain(|base, exponent| {
                if let Some(power) = monomial.get(base) {
                    *exponent = exponent.clone().min(power.clone());
                    true
                } else {
                    false
                }
            });
        }
        // Clear rational coefficient denominators, not integer content:
        // cancel((2*x+2)/x) retains (2*x+2), rather than 2*(x+1).
        let coefficients: Vec<_> = numerator
            .values()
            .map(|c| div(c, &den_coefficient))
            .collect();
        let scale = coefficients
            .iter()
            .fold(BigInt::one(), |s, c| s.lcm(c.denom()));
        let monomial_expr = |monomial: &Monomial| {
            self.mul_(
                monomial
                    .iter()
                    .filter_map(|(base, power)| {
                        let exponent = power - common.get(base).cloned().unwrap_or_default();
                        if exponent.is_zero() {
                            None
                        } else {
                            Some(self.pow_(base, &self.integer(exponent)))
                        }
                    })
                    .collect(),
            )
        };
        let terms = numerator
            .keys()
            .zip(coefficients)
            .map(|(monomial, coefficient)| {
                crate::recursion::go_on().ok()?;
                let integer = coefficient.numer() * (&scale / coefficient.denom());
                Some(self.mul_(vec![self.integer(integer), monomial_expr(monomial)]))
            })
            .collect::<Option<_>>()?;
        let p = self.add_(terms);
        let q = self.mul_(vec![self.integer(scale), monomial_expr(&den_monomial)]);
        Some(self.div_(&p, &q))
    }
}
