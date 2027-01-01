//! `Integral.principal_value()`: the Cauchy principal value of a definite
//! integral across the singularities of its integrand.
//!
//! Ported from SymPy 1.14 (`sympy/integrals/integrals.py`), Copyright (c)
//! SymPy Development Team, BSD-3-Clause.
#[allow(unused_imports)]
use crate::prelude::*;
#[allow(unused_imports)]
use bela_sets::prelude::*;

use num_complex::Complex64;

use crate::assume::{Fact, facts};
use crate::build::compare::is_comparable;
use crate::error::{Error, Result};
use crate::expr::{Compound, Context, Expr, Func, Node, Special};

use super::super::has_integral;
use super::definite::{number, quadrature};
use super::settle::integral;
use super::{EvalKw, IntegralHints};

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub trait IntegralPrincipalValueContext {
    /// `Integral.principal_value(**kwargs)` with the default method flags.
    fn integral_principal_value(&self, e: &Expr) -> Result<Expr>;
}

impl IntegralPrincipalValueContext for crate::Context {
    fn integral_principal_value(&self, e: &Expr) -> Result<Expr> {
        self.check(e)?;
        let limits = &e.args()[1..];
        if limits.len() != 1 || limits[0].args().len() != 3 {
            return Err(Error::InvalidArgument(
                "You need to insert a variable, lower_limit, and upper_limit correctly to calculate cauchy's principal value".into(),
            ));
        }
        let l = limits[0].args();
        let (x, a, b) = (&l[0], &l[1], &l[2]);
        let le = |p: &Expr, q: &Expr| {
            self.is_lt(q, p) == Some(false) && is_comparable(p) && is_comparable(q)
        };
        if !(is_comparable(a) && is_comparable(b) && le(a, b)) {
            return Err(Error::InvalidArgument(
                "The lower_limit must be smaller than or equal to the upper_limit to calculate cauchy's principal value. Also, a and b need to be comparable.".into(),
            ));
        }
        if a == b {
            return Ok(self.zero());
        }
        let f = &e.args()[0];
        // Those of `tan(x)` are finitely many only between two ends.
        let mut sing = self.singularities(f, x, &self.reals())?;
        let kind = crate::set_node::set_kind(&sing);
        if !matches!(kind, Some(Compound::FiniteSet | Compound::EmptySet)) {
            let interval = self.interval(a, b, false, false)?;
            sing = self.intersect2(&sing, &interval)?;
            if let Some(points) = crate::interval::finite_superset(self, &sing) {
                sing = self.finite_set(points, true)?;
            }
        }
        let sing: Vec<Expr> = match crate::set_node::set_kind(&sing) {
            Some(Compound::FiniteSet) => self.elements(&sing).to_vec(),
            Some(Compound::EmptySet) => vec![],
            _ => {
                return Err(Error::NotImplemented(format!(
                    "the singularities of {f} from {a} to {b}"
                )));
            }
        };
        let sing: Vec<Expr> = sing
            .into_iter()
            .filter(|s| is_comparable(s) && le(a, s) && le(s, b))
            .collect();
        for s in &sing {
            if s == a || s == b {
                return Err(Error::InvalidArgument(format!(
                    "The principal value is not defined in the given interval due to singularity at {}.",
                    crate::display::to_str(s)
                )));
            }
        }
        // Without a pole between finite ends it is the integral itself. The
        // difference of an antiderivative at the ends would miss its jumps.
        let is = |v: &Expr, s: Special| matches!(v.node(), Node::Special(t) if *t == s);
        if sing.is_empty() && !is(a, Special::NegativeInfinity) && !is(b, Special::Infinity) {
            let value = self.integral_doit(e, &IntegralHints::default())?;
            if value != self.nan() && !has_integral(&value) {
                return Ok(value);
            }
        }
        let mut expected = vec![];
        for at in samples(self, f, x) {
            if let Some(value) = estimate(self, &put(self, f, &at)?, x, (a, b), &sing) {
                expected.push((at, value));
            }
        }
        let agrees = |value: &Expr| -> Result<bool> {
            for (at, (v, size)) in &expected {
                if number(self, &put(self, value, at)?)
                    .is_some_and(|w| (w - v).norm() > ACCURACY * size)
                {
                    return Ok(false);
                }
            }
            Ok(true)
        };
        let taken_apart = || -> Result<Option<Expr>> {
            for apart in [by_terms, by_principal_parts] {
                if let Some(value) = apart(self, f, x, (a, b), &sing)?
                    && value != self.nan()
                    && !has_integral(&value)
                    && agrees(&value)?
                {
                    return Ok(Some(value));
                }
            }
            Ok(None)
        };
        // Nothing would show a jump of the antiderivative.
        let unchecked = expected.is_empty() && !sing.is_empty();
        if unchecked && let Some(value) = taken_apart()? {
            return Ok(value);
        }
        let big_f = self.integrate_kw(f, x, &EvalKw::default_kw(super::Conds::Piecewise))?;
        if !has_integral(&big_f) {
            let value = across(self, &big_f, x, (a, b), &sing)?;
            if agrees(&value)? {
                return Ok(value);
            }
        }
        // The antiderivative isn't known, or it jumps between the poles.
        if !unchecked && let Some(value) = taken_apart()? {
            return Ok(value);
        }
        Ok(e.clone())
    }
}

/// The accuracy of [`estimate`], of which a jump is far outside.
const ACCURACY: f64 = 1e-6;

/// Numbers for the parameters of `f`, as far as their signs allow them: an
/// antiderivative jumps for these too. One empty list without parameters.
fn samples(c: &Context, f: &Expr, x: &Expr) -> Vec<Vec<(Expr, Expr)>> {
    let symbols = c.free_symbols_sorted(f);
    let parameters: Vec<_> = symbols.into_iter().filter(|s| s != x).collect();
    if parameters.is_empty() {
        return vec![vec![]];
    }
    [[2_i64, 3, 5], [7, 4, 3]]
        .iter()
        .map(|numbers| {
            let value = |(i, s): (usize, &Expr)| {
                let n = numbers[i % numbers.len()] + (i / numbers.len()) as i64;
                let negative = facts(s).extended_positive() == Some(false);
                (s.clone(), c.int(if negative { -n } else { n }))
            };
            parameters.iter().enumerate().map(value).collect()
        })
        .collect()
}

fn put(c: &Context, e: &Expr, at: &[(Expr, Expr)]) -> Result<Expr> {
    at.iter()
        .try_fold(e.clone(), |e, (symbol, value)| c.subs_(&e, symbol, value))
}

/// The principal value from an antiderivative `big_f` that is continuous between
/// the poles `sing`.
fn across(
    c: &Context,
    big_f: &Expr,
    x: &Expr,
    (a, b): (&Expr, &Expr),
    sing: &[Expr],
) -> Result<Expr> {
    let mut i = if *a == c.neg_oo() && *b == c.oo() {
        let g = c.sub_(big_f, &c.subs_(big_f, x, &c.neg_(x))?);
        c.limit(&g, x, &c.oo(), "+")?
    } else {
        c.sub_(&c.limit(big_f, x, b, "-")?, &c.limit(big_f, x, a, "+")?)
    };
    let r = c.dummy(Some("r"), &[], None)?;
    for s in sing {
        let g = c.sub_(
            &c.subs_(big_f, x, &c.sub_(s, &r))?,
            &c.subs_(big_f, x, &c.add_(vec![s.clone(), r.clone()]))?,
        );
        i = c.add_(vec![i, c.limit(&g, &r, &c.zero(), "+")?]);
    }
    Ok(i)
}

/// The principal value by quadrature, and that of the absolute value: around a
/// pole `s` it is the integral of `f(s + t) + f(s - t)`, which is smooth. `None`
/// with parameters, or where the quadrature has no result.
fn estimate(
    c: &Context,
    f: &Expr,
    x: &Expr,
    (a, b): (&Expr, &Expr),
    sing: &[Expr],
) -> Option<(Complex64, f64)> {
    if sing.is_empty() || sing.len() > 8 || c.free_symbols(f).iter().any(|s| s != x) {
        return None;
    }
    let at: Vec<f64> = sing
        .iter()
        .map(|s| number(c, s).map(|z| z.re))
        .collect::<Option<_>>()?;
    let ends = [a, b]
        .into_iter()
        .filter_map(|e| number(c, e))
        .map(|z| z.re);
    let mut all: Vec<f64> = at.iter().copied().chain(ends).collect();
    all.sort_by(f64::total_cmp);
    let gap = all.windows(2).map(|w| w[1] - w[0]).fold(1.0_f64, f64::min);
    // Half of the smallest distance at most, and a power of 2.
    let exponent = (gap / 2.0).log2().floor();
    if !(-20.0..=0.0).contains(&exponent) {
        return None;
    }
    let power = |k: i64| c.pow_(&c.int(2), &c.int(k));
    let (near, far) = (exponent as i64 - 10, exponent as i64);
    let (inner, radius) = (power(near), power(far));
    let t = c.dummy(Some("t"), &[(Fact::Positive, true)], None).ok()?;
    let mut order: Vec<usize> = (0..sing.len()).collect();
    order.sort_by(|i, j| at[*i].total_cmp(&at[*j]));
    let mut total = (Complex64::default(), 0.0);
    let mut add = |(v, size): (Complex64, f64)| {
        total.0 += v;
        total.1 += size;
    };
    let mut from = a.clone();
    for s in order.into_iter().map(|i| &sing[i]) {
        add(quadrature::integral(c, f, x, &from, &c.sub_(s, &radius))?);
        let right = c.subs_(f, x, &c.add2_(s, &t)).ok()?;
        let left = c.subs_(f, x, &c.sub_(s, &t)).ok()?;
        let both = c.add2_(&right, &left);
        add(quadrature::integral(c, &both, &t, &inner, &radius)?);
        // Nearer to the pole the two halves have no common digits left.
        let middle = number(c, &c.subs_(&both, &t, &inner).ok()?)? * 2f64.powi(near as i32);
        add((middle, middle.norm()));
        from = c.add2_(s, &radius);
    }
    add(quadrature::integral(c, f, x, &from, b)?);
    Some(total)
}

/// The terms without a pole are integrals of their own, which see their jumps.
fn by_terms(
    c: &Context,
    f: &Expr,
    x: &Expr,
    (a, b): (&Expr, &Expr),
    sing: &[Expr],
) -> Result<Option<Expr>> {
    let Node::Add(terms) = f.node() else {
        return Ok(None);
    };
    let (mut regular, mut singular) = (vec![], vec![]);
    for term in terms.iter() {
        let mut finite = true;
        for s in sing {
            let there = c.subs_(term, x, s)?;
            finite &= number(c, &there).is_some()
                || !c.free_symbols(&there).is_empty() && !crate::interval::has_illegal(&there);
        }
        if finite { &mut regular } else { &mut singular }.push(term.clone());
    }
    if regular.is_empty() {
        return Ok(None);
    }
    let big_f = c.integrate_kw(
        &c.add_(singular),
        x,
        &EvalKw::default_kw(super::Conds::Piecewise),
    )?;
    if has_integral(&big_f) {
        return Ok(None);
    }
    let Some(rest) = integral(c, &c.add_(regular), x, (a, b), &IntegralHints::default())? else {
        return Ok(None);
    };
    Ok(Some(c.add2_(&across(c, &big_f, x, (a, b), sing)?, &rest)))
}

/// At simple poles with the residues `k`, the integral of `f - k/(x - s)`, and
/// the principal value of each `k/(x - s)`.
fn by_principal_parts(
    c: &Context,
    f: &Expr,
    x: &Expr,
    (a, b): (&Expr, &Expr),
    sing: &[Expr],
) -> Result<Option<Expr>> {
    if sing.is_empty() || *a == c.neg_oo() || *b == c.oo() {
        return Ok(None);
    }
    let (mut rest, mut value) = (vec![f.clone()], vec![]);
    for s in sing {
        let distance = c.sub_(x, s);
        let k = c.limit(&c.mul_(vec![f.clone(), distance.clone()]), x, s, "+")?;
        if number(c, &k).is_none() {
            return Ok(None);
        }
        rest.push(c.neg_(&c.div_(&k, &distance)));
        let log = c.func_(Func::Log, vec![c.div_(&c.sub_(b, s), &c.sub_(s, a))]);
        value.push(c.mul_(vec![k, log]));
    }
    let rest = integral(c, &c.add_(rest), x, (a, b), &IntegralHints::default())?;
    Ok(rest.map(|rest| {
        value.push(rest);
        c.add_(value)
    }))
}
