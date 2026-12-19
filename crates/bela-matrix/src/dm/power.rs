//! `M**n` with intermediate simplification (`_eval_pow_by_recursion_dotprodsimp`)
//! for a matrix of polynomials in symbols over `ZZ`, `QQ`, `ZZ_I` or `QQ_I`.
//!
//! Each product's entries are `dotprodsimp`ed, which for polynomial entries
//! is `expand(mul=True, multinomial=True)`: the canonical sum of monomials.
//! Expanding sums of products of large expressions is what made a 6x6
//! matrix of linear entries take over a minute to raise to the 16th power.
//! Here the products are taken over the polynomial domain and each entry is
//! converted to its expanded form once per step.
//!
//! The expression products are still built (without expanding, which is
//! cheap) to follow `prevsimp`: `dotprodsimp` reports whether it simplified
//! an entry, and an entry it left alone is never simplified again, so it
//! keeps the unexpanded product from then on. `expand` changes a product
//! unless the product already is its expanded form; only for those entries
//! is `dotprodsimp` itself consulted.
#[allow(unused_imports)]
use crate::prelude::*;

use super::super::{MResult, Matrix};
use crate::expr::{Expr, Node, Special};
use crate::number::Number;
use num_bigint::BigInt;
use num_rational::BigRational;
use num_traits::{One, Zero};
use std::sync::Arc;
use bela_polys::domain::{Coef, Dom};
use bela_polys::rings::{PolyRing, SPoly};
use bela_polytools::poly::gen_expr;

#[cfg(test)]
mod tests;

mod transform;

/// A dense square matrix over `ZZ`, `ZZ_I` or a polynomial ring over them,
/// row by row, standing for `data / denominator**scale`.
#[derive(Clone)]
struct PolyMatrix {
    n: usize,
    data: Arc<[Coef]>,
    scale: u32,
}

/// The integral domain of the products and the common denominator of the
/// input's coefficients, cleared before multiplying: rational arithmetic
/// would reduce every coefficient by a gcd in every operation.
struct Integral {
    k: Dom,
    denominator: BigInt,
}

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub trait DmPowerContext {
    /// `a**n` as `_eval_pow_by_recursion_dotprodsimp` computes it, for
    /// `n >= 2`, or `None` when the entries aren't polynomials in symbols
    /// over `ZZ`, `QQ`, `ZZ_I` or `QQ_I` (the caller then runs that
    /// algorithm on expressions).
    fn matrix_pow_polynomial(&self, a: &Matrix, n: u64) -> MResult<Option<Matrix>>;
}

impl DmPowerContext for crate::Context {
    fn matrix_pow_polynomial(&self, a: &Matrix, n: u64) -> MResult<Option<Matrix>> {
        if n < 2 || !a.is_square() || a.rows < 2 {
            return Ok(None);
        }
        // Matrices of numbers have their own exact paths, and an entry that
        // isn't an `Add`, `Mul` or `Pow` turns `prevsimp` off at once.
        if a.data.iter().all(|e| matches!(e.node(), Node::Number(_))) {
            return Ok(None);
        }
        if !a.data.iter().all(polynomial_shaped) {
            return Ok(None);
        }
        // A failed conversion (non-commutative entries, for example) means
        // the domain path doesn't apply: run the expression algorithm.
        let Some(dm) = self.matrix_to_dm(a).ok().flatten() else {
            return Ok(None);
        };
        let (ground, ring) = match &dm.dom {
            Dom::Poly(r) => {
                if r.symbols.iter().any(|g| {
                    let e = gen_expr(g);
                    !matches!(e.node(), Node::Symbol(_)) || e.maybe_nc()
                }) {
                    return Ok(None);
                }
                (&r.dom, Some(r))
            }
            d => (d, None),
        };
        let integral_ground = match ground {
            Dom::ZZ | Dom::QQ => Dom::ZZ,
            Dom::ZZ_I | Dom::QQ_I => Dom::ZZ_I,
            _ => return Ok(None),
        };
        let mut denominator = BigInt::one();
        for c in &dm.data {
            for_ground(c, &mut |g| {
                for d in denominators(g) {
                    denominator = lcm(&denominator, d);
                }
            });
        }
        let k = match ring {
            Some(r) => Dom::Poly(PolyRing::with_order(
                r.symbols.clone(),
                integral_ground,
                r.order.clone(),
            )),
            None => integral_ground,
        };
        let data: Arc<[Coef]> = dm
            .data
            .iter()
            .map(|c| match (c, &k) {
                (Coef::Poly(p), Dom::Poly(r)) => {
                    Coef::Poly(std::sync::Arc::new(SPoly::from_terms(
                        r,
                        p.terms
                            .iter()
                            .map(|(m, g)| (m.clone(), scaled(g, &denominator))),
                    )))
                }
                (Coef::Poly(p), _) => scaled(&p.constant(), &denominator),
                (g, Dom::Poly(r)) => Coef::Poly(std::sync::Arc::new(SPoly::ground(
                    r,
                    scaled(g, &denominator),
                ))),
                (g, _) => scaled(g, &denominator),
            })
            .collect();
        let start = PolyMatrix {
            n: a.rows,
            data,
            scale: 1,
        };
        let integral = Integral { k, denominator };
        let mut prevsimp = vec![true; a.data.len()];
        Ok(self
            .pow_polynomial_rec(a, &start, &integral, n, &mut prevsimp)
            .map(|(m, _)| m))
    }
}

/// Call `f` on each ground coefficient of a domain element.
fn for_ground(c: &Coef, f: &mut impl FnMut(&Coef)) {
    match c {
        Coef::Poly(p) => p.terms.iter().for_each(|(_, g)| f(g)),
        g => f(g),
    }
}

/// The denominators of a ground coefficient's rational parts.
fn denominators(g: &Coef) -> Vec<&BigInt> {
    match g {
        Coef::Rat(r) => vec![r.denom()],
        Coef::GRat(q) => vec![q.0.denom(), q.1.denom()],
        _ => vec![],
    }
}

fn lcm(a: &BigInt, b: &BigInt) -> BigInt {
    match Dom::ZZ.lcm(&Coef::Int(a.clone()), &Coef::Int(b.clone())) {
        Coef::Int(v) => v,
        _ => unreachable!("an integer lcm"),
    }
}

/// A ground coefficient times `denominator`, in `ZZ` or `ZZ_I`.
fn scaled(g: &Coef, denominator: &BigInt) -> Coef {
    let part = |r: &BigRational| r.numer() * (denominator / r.denom());
    match g {
        Coef::Int(v) => Coef::Int(v * denominator),
        Coef::Rat(r) => Coef::Int(part(r)),
        Coef::GInt(q) => Coef::GInt(Box::new((&q.0 * denominator, &q.1 * denominator))),
        Coef::GRat(q) => Coef::GInt(Box::new((part(&q.0), part(&q.1)))),
        _ => unreachable!("a ground coefficient of ZZ, QQ, ZZ_I or QQ_I"),
    }
}

/// Every power in `e` has a positive integer exponent, and every number is
/// an integer, a rational or `I`: expanding products of such expressions
/// gives polynomials, which `dotprodsimp` doesn't `cancel`.
fn polynomial_shaped(e: &Expr) -> bool {
    let mut pending = vec![e];
    while let Some(e) = pending.pop() {
        match e.node() {
            Node::Number(Number::Integer(_) | Number::Rational(_)) => {}
            Node::Special(Special::ImaginaryUnit) | Node::Symbol(_) => {}
            Node::Add(args) | Node::Mul(args) => pending.extend(args.iter()),
            Node::Pow([base, exponent]) => {
                if !matches!(exponent.node(), Node::Number(Number::Integer(k)) if !k.is_negative() && !k.is_zero())
                {
                    return false;
                }
                pending.push(base);
            }
            _ => return false,
        }
    }
    true
}

/// The product of two square matrices over `k`.
fn poly_matmul(x: &PolyMatrix, y: &PolyMatrix, k: &Dom) -> PolyMatrix {
    if Arc::ptr_eq(&x.data, &y.data)
        && let Some(square) = transform::polynomial_square(x, k)
    {
        return square;
    }
    let n = x.n;
    let mut data = Vec::with_capacity(n * n);
    for i in 0..n {
        for j in 0..n {
            data.push(
                k.dot(
                    (0..n)
                        .map(|l| (&x.data[i * n + l], &y.data[l * n + j]))
                        .filter(|(p, q)| !p.is_zero() && !q.is_zero()),
                ),
            );
        }
    }
    PolyMatrix {
        n,
        data: data.into(),
        scale: x.scale + y.scale,
    }
}

/// `(x + I*y)/divisor`, for `x + I*y` in `ZZ` or `ZZ_I`, as its real and
/// imaginary addends (none for zero).
fn ground_parts(c: &crate::Context, g: &Coef, divisor: &BigInt) -> [Option<Expr>; 2] {
    let part = |v: &BigInt| {
        (!v.is_zero()).then(|| c.number_rat(BigRational::new(v.clone(), divisor.clone())))
    };
    match g {
        Coef::Int(v) => [part(v), None],
        Coef::GInt(q) => [part(&q.0), part(&q.1)],
        _ => unreachable!("a ground coefficient of ZZ or ZZ_I"),
    }
}

/// `Context` methods of this module used only here.
trait DmPowerContextInternal {
    /// `expand(e)` of the expression of a domain element: the sum over
    /// its monomials of the real and imaginary parts of each coefficient
    /// times the monomial.
    fn expanded_expr(&self, x: &Coef, k: &Dom, divisor: &BigInt) -> Expr;
    /// One level of `_eval_pow_by_recursion_dotprodsimp`, returning the
    /// expression matrix with the domain matrix it stands for, or `None`
    /// if `dotprodsimp` did anything but expand.
    fn pow_polynomial_rec(
        &self,
        a: &Matrix,
        dm: &PolyMatrix,
        integral: &Integral,
        n: u64,
        prevsimp: &mut [bool],
    ) -> Option<(Matrix, PolyMatrix)>;
}

impl DmPowerContextInternal for crate::Context {
    fn expanded_expr(&self, x: &Coef, k: &Dom, divisor: &BigInt) -> Expr {
        let i_unit = self.special(Special::ImaginaryUnit);
        let mut terms = vec![];
        let mut push = |parts: [Option<Expr>; 2], monomial: Vec<Expr>| {
            let [re, im] = parts;
            if let Some(re) = re {
                let mut factors = vec![re];
                factors.extend(monomial.iter().cloned());
                terms.push(self.mul_(factors));
            }
            if let Some(im) = im {
                let mut factors = vec![im, i_unit.clone()];
                factors.extend(monomial);
                terms.push(self.mul_(factors));
            }
        };
        match (x, k) {
            (Coef::Poly(p), Dom::Poly(r)) => {
                let gens: Vec<Expr> = r.symbols.iter().map(gen_expr).collect();
                for (m, coefficient) in p.terms.iter() {
                    let monomial = gens
                        .iter()
                        .zip(m.iter())
                        .filter(|&(_, &e)| e != 0)
                        .map(|(g, &e)| self.pow_(g, &self.int(e as i64)))
                        .collect();
                    push(ground_parts(self, coefficient, divisor), monomial);
                }
            }
            _ => push(ground_parts(self, x, divisor), vec![]),
        }
        self.add_(terms)
    }
    fn pow_polynomial_rec(
        &self,
        a: &Matrix,
        dm: &PolyMatrix,
        integral: &Integral,
        n: u64,
        prevsimp: &mut [bool],
    ) -> Option<(Matrix, PolyMatrix)> {
        if n == 1 {
            return Some((a.clone(), dm.clone()));
        }
        let ((xe, xd), (ye, yd)) = if n % 2 == 1 {
            (
                (a.clone(), dm.clone()),
                self.pow_polynomial_rec(a, dm, integral, n - 1, prevsimp)?,
            )
        } else {
            let half = self.pow_polynomial_rec(a, dm, integral, n / 2, prevsimp)?;
            (half.clone(), half)
        };
        let product = self.matrix_mul(&xe, &ye);
        let k = &integral.k;
        let reduced = poly_matmul(&xd, &yd, k);
        let divisor = num_traits::pow(integral.denominator.clone(), reduced.scale as usize);
        let mut data = Vec::with_capacity(product.data.len());
        for (i, (entry, value)) in product.data.iter().zip(reduced.data.iter()).enumerate() {
            if !prevsimp[i] {
                data.push(entry.clone());
                continue;
            }
            let expanded = if value.is_zero() {
                self.zero()
            } else {
                self.expanded_expr(value, k, &divisor)
            };
            if &expanded == entry {
                let (simplified, flag) = self.dotprodsimp_with(entry);
                if simplified != expanded {
                    return None;
                }
                prevsimp[i] = flag;
            }
            data.push(expanded);
        }
        Some((Matrix::new(product.rows, product.cols, data), reduced))
    }
}
