//! Bounded derivative-divides substitution in Q[t], with t = sin(x) or
//! cos(x). The complementary trig factor b satisfies b² = 1-t² and
//! dt/dx = ±b. Divisibility and composition are exact, not numerical tests.
use std::sync::Arc;

use bela_core::{Context, Expr, Func, Node, Number, Result, Special};
use bela_polys::domain::{Coef, Dom};
use bela_polys::rings::{PolyRing, SPoly};
use bela_polytools::bridge::{expr_gen, from_sympy, to_sympy};

mod outer;

const DEGREE: usize = 32;
const NODES: usize = 192;

pub(crate) enum Attempt {
    Primitive(Expr),
    Hold,
    Miss,
}

struct Chart<'a> {
    t: &'a Expr,
    trig: Option<Trig<'a>>,
    ring: Arc<PolyRing>,
}

struct Trig<'a> {
    b: &'a Expr,
    sin_double: &'a Expr,
    cos_double: &'a Expr,
    sine: bool,
}

impl Chart<'_> {
    // A(t) + b B(t), in the quotient by b² - (1 - t²). Do not
    // expand a principal power or use sqrt(1 - t²) for b.
    fn polynomial(&self, e: &Expr) -> Option<(SPoly, SPoly)> {
        let z = || SPoly::zero(&self.ring);
        let one = || SPoly::one(&self.ring);
        let t = || SPoly::generator(&self.ring, 0);
        let complement = || one().sub(&t().pow(2));
        let product = |(a, b): (SPoly, SPoly), (c, d): (SPoly, SPoly)| {
            if a.degree(0).max(b.degree(0) + 1) + c.degree(0).max(d.degree(0) + 1) > DEGREE as i64 {
                return None;
            }
            Some((
                a.mul(&c).add(&b.mul(&d).mul(&complement())),
                a.mul(&d).add(&b.mul(&c)),
            ))
        };
        if e == self.t {
            return Some((t(), z()));
        }
        if let Some(trig) = &self.trig {
            if e == trig.b {
                return Some((z(), one()));
            }
            if e == trig.sin_double {
                return Some((z(), t().add(&t())));
            }
            if e == trig.cos_double {
                let p = t().pow(2);
                let p = p.add(&p).sub(&one());
                return Some((if trig.sine { p.neg() } else { p }, z()));
            }
        }
        match e.node() {
            Node::Number(Number::Integer(_) | Number::Rational(_)) => {
                let q = from_sympy(e, &Dom::QQ).ok()?;
                Some((SPoly::ground(&self.ring, q), z()))
            }
            Node::Add(items) => items.iter().try_fold((z(), z()), |(a, b), e| {
                let (c, d) = self.polynomial(e)?;
                Some((a.add(&c), b.add(&d)))
            }),
            Node::Mul(items) => items
                .iter()
                .try_fold((one(), z()), |acc, e| product(acc, self.polynomial(e)?)),
            Node::Pow([base, ex]) => {
                let n = usize::try_from(crate::rde::special::as_i64(ex)?).ok()?;
                if n > DEGREE {
                    return None;
                }
                let (a, b) = self.polynomial(base)?;
                if b.is_zero() {
                    return (a.degree(0).saturating_mul(n as i64) <= DEGREE as i64)
                        .then(|| (a.pow(n), z()));
                }
                (0..n).try_fold((one(), z()), |acc, _| product(acc, (a.clone(), b.clone())))
            }
            _ => None,
        }
    }
}

fn expr(c: &Context, p: &SPoly, t: &Expr) -> Result<Expr> {
    let terms = p
        .ordered_terms()
        .into_iter()
        .map(|(m, a)| to_sympy(c, &a) * t.powi(m[0] as i64));
    c.add(terms.collect::<Vec<_>>())
}

fn primitive_poly(p: &SPoly) -> SPoly {
    let k = p.k();
    SPoly::from_terms(
        &p.ring,
        p.ordered_terms().into_iter().map(|(m, a)| {
            let n = m[0] + 1;
            (
                vec![n],
                k.mul(
                    &a,
                    &Coef::Rat(num_rational::BigRational::new(1.into(), n.into())),
                ),
            )
        }),
    )
}

// For a nonconstant g the leading term in each power g^i has a distinct
// degree. Subtract it successively; any remainder proves p is not in Q[g].
fn compose_inverse(p: &SPoly, g: &SPoly) -> Option<SPoly> {
    let (m, lc) = g.leading_term()?;
    let degree = m[0];
    let mut p = p.clone();
    let mut terms = Vec::new();
    while let Some((mon, a)) = p.leading_term() {
        if mon[0] % degree != 0 {
            return None;
        }
        let power = mon[0] / degree;
        let scale = p.k().exquo(a, &p.k().pow(lc, power)).ok()?;
        p = p.sub(&g.pow(power).mul_ground(&scale));
        terms.push((vec![power], scale));
    }
    Some(SPoly::from_terms(&g.ring, terms))
}

/// Rewrite x-dependent polynomial subtrees as polynomials in u, allowing
/// f to have arbitrary scalar function heads. At no point do we rewrite the
/// meaning of a function (e.g. split a radical or a logarithm).
fn pull_back(
    c: &Context,
    e: &Expr,
    x: &Expr,
    chart: &Chart<'_>,
    g: &SPoly,
    u: &Expr,
) -> Result<Option<Expr>> {
    if let Some((a, b)) = chart.polynomial(e)
        && b.is_zero()
        && let Some(q) = compose_inverse(&a, g)
    {
        return expr(c, &q, u).map(Some);
    }
    if !crate::has(e, x) {
        return Ok(Some(e.clone()));
    }
    let mut pairs = Vec::new();
    for arg in e.args() {
        let Some(sub) = pull_back(c, arg, x, chart, g, u)? else {
            return Ok(None);
        };
        if arg != &sub {
            pairs.push((arg.clone(), sub));
        }
    }
    let res = c.xreplace_pairs_pub(e, &pairs);
    Ok((!crate::has(&res, x)).then_some(res))
}

// Bound both the traversed tree and the work hidden in nested integer
// powers. Keep arbitrary-size rational inputs out of this optional search.
fn small_tree(e: &Expr, depth: usize, fuel: &mut usize) -> bool {
    if *fuel == 0 || depth == 0 {
        return false;
    }
    *fuel -= 1;
    match e.node() {
        Node::Special(
            Special::Infinity | Special::NegativeInfinity | Special::NaN | Special::ComplexInfinity,
        ) => false,
        Node::Number(Number::Integer(n)) => n.to_i64().is_some(),
        Node::Number(Number::Rational(q)) => {
            q.numer().to_i64().is_some() && q.denom().to_i64().is_some()
        }
        Node::Pow([base, ex]) if let Some(n) = crate::rde::special::as_i64(ex) => {
            let n = n.unsigned_abs().max(1);
            if n > DEGREE as u64 {
                return false;
            }
            let before = *fuel;
            if !small_tree(base, depth - 1, fuel) {
                return false;
            }
            let extra = (before - *fuel) * (n as usize - 1);
            if extra > *fuel {
                return false;
            }
            *fuel -= extra;
            true
        }
        _ => e.args().iter().all(|a| small_tree(a, depth - 1, fuel)),
    }
}

pub(crate) fn integrate(c: &Context, f: &Expr, x: &Expr) -> Result<Attempt> {
    let Node::Mul(factors) = f.node() else {
        return Ok(Attempt::Miss);
    };
    if !matches!(x.node(), Node::Symbol(_))
        || !small_tree(f, 24, &mut { NODES })
        || !crate::has_node(f, |e| {
            matches!(e.node(), Node::Func(Func::Sin | Func::Cos, _))
        })
        || !bela_core::assume::commutes(f)
    {
        return Ok(Attempt::Miss);
    }
    let sin = c.func(Func::Sin, std::slice::from_ref(x))?;
    let cos = c.func(Func::Cos, std::slice::from_ref(x))?;
    let x2 = c.int(2) * x;
    let sin2 = c.func(Func::Sin, std::slice::from_ref(&x2))?;
    if ![&sin, &cos, &sin2].iter().any(|a| crate::has(f, a)) {
        return Ok(Attempt::Miss);
    }
    let cos2 = c.func(Func::Cos, &[x2])?;
    for (t, b, sine) in [(&cos, &sin, false), (&sin, &cos, true)] {
        let chart = Chart {
            t,
            trig: Some(Trig {
                b,
                sin_double: &sin2,
                cos_double: &cos2,
                sine,
            }),
            ring: PolyRing::new(vec![expr_gen(t)], Dom::QQ),
        };
        let mut outer_factors = Vec::new();
        let mut prefactor = Vec::new();
        for factor in factors {
            if chart.polynomial(factor).is_some() {
                prefactor.push(factor.clone());
            } else {
                outer_factors.push(factor.clone());
            }
        }
        if outer_factors.is_empty() || prefactor.is_empty() {
            continue;
        }
        let Some((a, b)) = chart.polynomial(&c.mul(prefactor)?) else {
            continue;
        };
        if !a.is_zero() || b.is_zero() {
            continue;
        }
        let numerator = if sine { b } else { b.neg() };
        let whole = c.mul(outer_factors.clone())?;
        // An affine change of the substitution variable does not affect
        // divisibility or composition. Normalize to avoid trying duplicates.
        let monic_zero = |p: SPoly| {
            let (_, lc) = p.leading_term()?;
            (!p.is_ground()).then_some(())?;
            p.sub(&SPoly::ground(&p.ring, p.constant()))
                .quo_ground(lc)
                .ok()
        };
        let mut candidates = monic_zero(primitive_poly(&numerator))
            .into_iter()
            .collect::<Vec<_>>();
        for n in bela_core::traverse::post_order(&outer_factors) {
            if let Some((p, b)) = chart.polynomial(&n)
                && b.is_zero()
                && let Some(p) = monic_zero(p)
                && !candidates.contains(&p)
            {
                candidates.push(p);
            }
        }
        let u = c.dummy(Some("u"), &[], None)?;
        // The outer solver uses the same polynomial parser with u as generator.
        let outer_ring = PolyRing::new(vec![expr_gen(&u)], Dom::QQ);
        let out = Chart {
            t: &u,
            trig: None,
            ring: outer_ring,
        };
        for g in candidates {
            let Ok((q, r)) = numerator.div(&g.diff_in(0)) else {
                continue;
            };
            if !r.is_zero() {
                continue;
            }
            let Some(q) = compose_inverse(&q, &g) else {
                continue;
            };
            let Some(outer_f) = pull_back(c, &whole, x, &chart, &g, &u)? else {
                continue;
            };
            let inner = expr(c, &q, &u)? * outer_f;
            if let Some(primitive) = outer::integrate(c, &inner, &u, &out)? {
                return Ok(Attempt::Primitive(c.xreplace1(
                    &primitive,
                    &u,
                    &expr(c, &g, t)?,
                )));
            }
        }
        if let Node::Pow([radicand, power]) = whole.node()
            && *power == -c.half()
            && let Some((p, b)) = chart.polynomial(radicand)
            && b.is_zero()
            && p.degree(0) >= 4
            && p.gcd(&p.diff_in(0)).is_ok_and(|g| g.is_ground())
        {
            let degree = p.degree(0);
            // On a squarefree curve y²=P(t), deg N < genus gives a
            // nonzero holomorphic differential N dt/y. It has no
            // elementary primitive. Degree >= 5 also keeps the ordinary
            // elliptic rules available in genus one.
            let holomorphic = degree >= 5 && numerator.degree(0) < (degree - 1) / 2;
            // A quartic with linear numerator can have simple poles at
            // infinity. If the derivative substitution does not reduce
            // the quartic to a quadratic, leave this algebraic differential
            // to a future reduction algorithm rather than search the
            // original trigonometric tower. This is a budget decision, not
            // a proof that an elementary primitive is impossible.
            let unreduced_quartic = degree == 4
                && numerator.degree(0) == 1
                && compose_inverse(&p, &primitive_poly(&numerator)).is_none();
            if holomorphic || unreduced_quartic {
                return Ok(Attempt::Hold);
            }
        }
    }
    Ok(Attempt::Miss)
}

#[cfg(test)]
mod tests;
