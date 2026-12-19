//! Truncated power series with rational coefficients: reading a series
//! `c_1*x + c_2*x**2 + ... + O(x**m)` into its coefficients, composing it
//! with elementary functions in `O(n**2)` coefficient operations, and
//! building the canonical expression back.
//!
//! SymPy composes by substituting the argument's series into the outer
//! Taylor polynomial and expanding the powers, letting `Order` absorb the
//! high terms; with rational coefficients the result is the truncated
//! series, an `Add` of `c_k*x**k` terms and `O(x**N)`, whichever way its
//! coefficients are computed.
#[allow(unused_imports)]
use crate::prelude::*;

use num_rational::BigRational;
use num_traits::{One, Zero};

use super::order::{order_expr, order_vp};
use super::*;

/// The coefficients (by degree) of a polynomial part and the exponent of
/// the Order term at `x = 0`, if any.
pub(crate) type RationalSeries = (Vec<BigRational>, Option<usize>);

fn rational(e: &Expr) -> Option<BigRational> {
    match e.as_number()? {
        n @ (Number::Integer(_) | Number::Rational(_)) => n.to_big_rational(),
        _ => None,
    }
}

/// The degree of `x` or `x**k` (a positive integer `k`).
fn monomial_degree(e: &Expr, x: &Expr) -> Option<usize> {
    if e == x {
        return Some(1);
    }
    match e.node() {
        Node::Pow([b, k]) if b == x => match k.as_number()? {
            Number::Integer(i) => usize::try_from(i.to_big()).ok().filter(|&k| k > 0),
            _ => None,
        },
        _ => None,
    }
}

/// `c*x**k` as `(k, c)`.
fn term(e: &Expr, x: &Expr) -> Option<(usize, BigRational)> {
    if let Some(c) = rational(e) {
        return Some((0, c));
    }
    if let Some(k) = monomial_degree(e, x) {
        return Some((k, BigRational::one()));
    }
    match e.node() {
        Node::Mul(args) if args.len() == 2 => {
            let c = rational(&args[0])?;
            Some((monomial_degree(&args[1], x)?, c))
        }
        _ => None,
    }
}

/// `O(x**m)` (or `O(x)`, `m = 1`) at `x = 0`: `m`.
fn order_exponent(o: &Expr, x: &Expr) -> Option<usize> {
    let vp = order_vp(o);
    if vp.len() != 1 || vp[0].0 != *x || !vp[0].1.is_zero() {
        return None;
    }
    monomial_degree(order_expr(o).ok()?, x)
}

/// `s` as a polynomial in `x` with rational coefficients plus an optional
/// `O(x**m)` at 0, or `None`.
pub(crate) fn rational_series(s: &Expr, x: &Expr) -> Option<RationalSeries> {
    let terms: &[Expr] = match s.node() {
        Node::Add(args) => args,
        _ => std::slice::from_ref(s),
    };
    let mut coeffs: Vec<BigRational> = vec![];
    let mut order = None;
    for t in terms {
        if is_order(t) {
            if order.is_some() {
                return None;
            }
            order = Some(order_exponent(t, x)?);
            continue;
        }
        let (k, c) = term(t, x)?;
        if coeffs.len() <= k {
            coeffs.resize(k + 1, BigRational::zero());
        }
        coeffs[k] += c;
    }
    Some((coeffs, order))
}

/// `exp(p)` modulo `x**n` for `p(0) = 0`: `e' = p'*e`.
pub(crate) fn exp_coeffs(p: &[BigRational], n: usize) -> Vec<BigRational> {
    let mut e = vec![BigRational::zero(); n];
    if n == 0 {
        return e;
    }
    e[0] = BigRational::one();
    for k in 1..n {
        let mut s = BigRational::zero();
        for j in 1..=k.min(p.len().saturating_sub(1)) {
            if !p[j].is_zero() && !e[k - j].is_zero() {
                s += &p[j] * &e[k - j] * BigRational::from_integer(j.into());
            }
        }
        e[k] = s / BigRational::from_integer(k.into());
    }
    e
}

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub trait AsymptoticTruncatedContextInternal {
    /// `sum(c_k*x**k for k < n) + O(x**n)`.
    fn series_from_coeffs(&self, c: &[BigRational], x: &Expr, n: usize) -> Result<Expr>;
}

impl AsymptoticTruncatedContextInternal for crate::Context {
    fn series_from_coeffs(&self, c: &[BigRational], x: &Expr, n: usize) -> Result<Expr> {
        let mut terms = vec![];
        for (k, ck) in c.iter().enumerate().take(n) {
            if ck.is_zero() {
                continue;
            }
            let ck = self.number_rat(ck.clone());
            terms.push(match k {
                0 => ck,
                1 => self.mul_r(vec![ck, x.clone()])?,
                _ => self.mul_r(vec![ck, self.pow_r(x, &self.int(k as i64))?])?,
            });
        }
        terms.push(self.asymptotic_order_x(&self.pow_r(x, &self.int(n as i64))?, x)?);
        self.add_r(terms)
    }
}
