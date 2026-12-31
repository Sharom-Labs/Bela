//! The antiderivative from a substitution: the rational function of `u`, its
//! integral, and `u` as an expression.
use bela_core::{Context, Expr};
use bela_integrals::prelude::*;
use bela_integrals::{IntegralHints, RatintFlags, has, is_integral};
use bela_polys::densebasic::dup_convert;
use bela_polys::densetools::{dup_clear_denoms, dup_primitive};
use bela_polys::domain::{Coef, Dom};
use bela_polytools::poly::coef_to_expr;

use crate::field::Field;
use crate::integrand::{Integrand, Root, factors};
use crate::search::Composed;

type Fraction = (Vec<Coef>, Vec<Coef>);

/// `p` times a constant, with coefficients that have no denominators and
/// nothing in common.
pub(crate) fn primitive(k: &Dom, p: &[Coef]) -> Option<Vec<Coef>> {
    let ring = k.get_ring();
    let (_, p) = dup_clear_denoms(p, k, Some(&ring), true);
    let (_, p) = dup_primitive(&p, &ring).ok()?;
    Some(dup_convert(&p, &ring, k))
}

/// The powers of the variable in `p`.
fn exponents(p: &[Coef]) -> impl Iterator<Item = usize> {
    let zero = |i: &usize| !p[p.len() - 1 - i].is_zero();
    (0..p.len()).filter(zero)
}

/// A rational function of `w = u**power`, or of `1/u**power`, whose integral
/// is the one asked for.
struct Outer {
    function: Fraction,
    power: usize,
    inverted: bool,
}

/// The sum of the terms over one denominator.
fn sum(k: &Dom, index: usize, terms: &Composed<Dom>) -> Option<Fraction> {
    // `p(u**index)`.
    let spread = |p: &Vec<Coef>| {
        let mut out = vec![];
        for (i, c) in p.iter().enumerate() {
            if i > 0 {
                out.extend(vec![k.integer(0); index - 1]);
            }
            out.push(c.clone());
        }
        out
    };
    let mut total: Fraction = (vec![], k.unit());
    for t in terms {
        let above = k.poly_mul(&spread(&t.numerator), &k.monomial(k.integer(1), t.power));
        let below = spread(&t.denominator);
        let sum = k.poly_add(&k.poly_mul(&total.0, &below), &k.poly_mul(&above, &total.1));
        total = k.reduced(&sum, &k.poly_mul(&total.1, &below))?;
    }
    (!total.0.is_empty()).then_some(total)
}

/// `h(u) du` in the simplest variable. `constant` says that `u` is a constant
/// over a function.
fn outer(k: &Dom, (above, below): Fraction, constant: bool) -> Option<Outer> {
    // `u*h(u)` depends on `w = u**power`, and `h(u) du = u*h(u)/(power*w) dw`.
    let above = k.poly_mul(&above, &k.monomial(k.integer(1), 1));
    let (above, below) = k.reduced(&above, &below)?;
    let step = |p: &[Coef]| {
        let first = exponents(p).next().unwrap_or(0);
        exponents(p).fold(0, |g, i| num_integer::gcd(g, i - first))
    };
    let first = |p: &[Coef]| exponents(p).next().unwrap_or(0);
    let mut power = num_integer::gcd(step(&above), step(&below));
    power = num_integer::gcd(power, first(&above).abs_diff(first(&below)));
    if power == 0 {
        // A single power: its integral is one, or a logarithm of `u`.
        power = 1;
    }
    // One of them has a constant term.
    let packed = |p: Vec<Coef>| {
        let last = p.len() - 1;
        let kept = p.into_iter().enumerate();
        let kept = kept.filter(|(i, _)| (last - i) % power == 0);
        kept.map(|(_, c)| c).collect::<Vec<_>>()
    };
    let (mut above, mut below) = (packed(above), packed(below));
    if constant {
        // `dw/w` changes its sign with `1/w` for `w`.
        let flipped = |p: Vec<Coef>, degree: usize| {
            let mut out: Vec<Coef> = p.into_iter().rev().collect();
            out.extend(vec![k.integer(0); degree + 1 - out.len()]);
            let zeros = out.iter().take_while(|c| c.is_zero()).count();
            out.drain(..zeros);
            out
        };
        let degree = above.len().max(below.len()) - 1;
        above = k.poly_sub(&vec![], &flipped(above, degree));
        below = flipped(below, degree);
    }
    below = k.poly_mul(&below, &k.monomial(k.integer(power as i64), 1));
    Some(Outer {
        function: k.reduced(&above, &below)?,
        power,
        inverted: constant,
    })
}

fn polynomial(c: &Context, p: &[Coef], x: &Expr) -> Expr {
    let terms = p.iter().enumerate().map(|(i, e)| {
        let power = c.pow_(x, &c.int((p.len() - 1 - i) as i64));
        c.mul_(vec![coef_to_expr(c, e), power])
    });
    c.add_(terms.collect())
}

/// `p` as a product, up to the constant that is returned.
fn product(c: &Context, k: &Dom, p: &[Coef], x: &Expr) -> Option<(Coef, Vec<Expr>)> {
    let ring = k.get_ring();
    let mut leading = p.first()?.clone();
    let mut out = vec![];
    for (factor, times) in factors(k, p)? {
        let factor = primitive(k, &factor)?;
        for _ in 0..times {
            leading = Field::quotient(k, &leading, factor.first()?)?;
        }
        let factor = polynomial(c, &dup_convert(&factor, k, &ring), x);
        out.push(c.pow_(&factor, &c.int(times as i64)));
    }
    Some((leading, out))
}

/// The quotient of two polynomials, each as a product, and the constant in
/// front of it.
fn quotient(c: &Context, k: &Dom, (p, q): &Fraction, x: &Expr) -> Option<(Expr, Expr)> {
    let (a, above) = product(c, k, p, x)?;
    let (b, below) = product(c, k, q, x)?;
    let constant = coef_to_expr(c, &Field::quotient(k, &a, &b)?);
    Some((constant, c.div_(&c.mul_(above), &c.mul_(below))))
}

/// An antiderivative of the rational function `h` of `w`.
pub(crate) fn rational_integral(c: &Context, k: &Dom, h: &Fraction, w: &Expr) -> Option<Expr> {
    let (constant, h) = quotient(c, k, h, w)?;
    let i = c.integral_indef(&h, w).ok()?;
    let found = if is_integral(&i) {
        c.integral_doit(&i, &IntegralHints::default()).ok()?
    } else {
        i
    };
    let whole = |e: &Expr| {
        !bela_core::traverse::post_order(std::slice::from_ref(e))
            .iter()
            .any(is_integral)
    };
    let found = if whole(&found) {
        found
    } else {
        c.ratint(&h, w, &RatintFlags::default()).ok()?
    };
    if !whole(&found) {
        return None;
    }
    Some(times(c, constant, found))
}

/// `constant*e`, multiplied into a sum.
fn times(c: &Context, constant: Expr, e: Expr) -> Expr {
    match e.node() {
        bela_core::Node::Add(terms) => c.add_(
            terms
                .iter()
                .map(|t| c.mul_(vec![constant.clone(), t.clone()]))
                .collect(),
        ),
        _ => c.mul_(vec![constant, e]),
    }
}

/// `(numerator/(scale*y))**power` or its inverse, for the `y` of the integrand.
fn substitution(
    c: &Context,
    x: &Expr,
    k: &Dom,
    integrand: &Integrand,
    root: &Root,
    (numerator, scale): (&Vec<Coef>, &Vec<Coef>),
    (power, inverted): (usize, bool),
) -> Option<Expr> {
    let (above, below) = &integrand.scale;
    let p = k.power(&k.poly_mul(numerator, below), power);
    let q = k.power(&k.poly_mul(scale, above), power);
    let (mut p, mut q) = k.reduced(&p, &q)?;
    // In the denominator, for now.
    let mut exponent = ((integrand.power * power) as i64, root.index as i64);
    if inverted {
        std::mem::swap(&mut p, &mut q);
        exponent.0 = -exponent.0;
    }
    // `R/R**(1/2)` is `R**(1/2)`.
    if !inverted
        && above.len() == 1
        && below.len() == 1
        && let Some((quotient, rest)) = k.poly_div(&p, &integrand.radicand)
        && rest.is_empty()
    {
        p = quotient;
        exponent.0 -= exponent.1;
    }
    let (constant, rational) = quotient(c, k, &(p, q), x)?;
    let exponent = c.rat((-exponent.0).into(), exponent.1.into());
    Some(c.mul_(vec![constant, rational, c.pow_(&root.base, &exponent)]))
}

/// The antiderivative of the integrand by `u = numerator/(scale*y)`.
pub(crate) fn antiderivative(
    c: &Context,
    x: &Expr,
    k: &Dom,
    integrand: &Integrand,
    root: &Root,
    (numerator, scale): (&Vec<Coef>, &Vec<Coef>),
    terms: &Composed<Dom>,
) -> Option<Expr> {
    let constant = numerator.len() == 1;
    let h = outer(k, sum(k, integrand.index, terms)?, constant)?;
    let w = c.dummy(Some("u"), &[], None).ok()?;
    let found = rational_integral(c, k, &h.function, &w)?;
    let u = substitution(
        c,
        x,
        k,
        integrand,
        root,
        (numerator, scale),
        (h.power, h.inverted),
    )?;
    debug_assert!(!has(&found, x));
    Some(c.xreplace1(&found, &w, &u))
}
