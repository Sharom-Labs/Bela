//! Infinite products of rational factors.
//!
//! With `f = c*(k - r1)*...*(k - rd)/((k - s1)*...*(k - se))` the partial
//! products are quotients of gamma values, so they behave like
//! `c**N * N**(sigma) * gamma(a - s1)*.../(gamma(a - r1)*...)` where
//! `sigma = s1 + ... - r1 - ...` when `d = e`. The product converges to a
//! number other than zero exactly for `d = e`, `c = 1`, and `sigma = 0`.
use super::*;
use bela_polytools::poly::Poly;
use bela_simplify::prelude::GammasimpContext as _;

use crate::assume::Fact;
use crate::expr::Special;

/// Up to this index the signs of the factors are looked at one by one.
const MAX_SIGNS: i64 = 1000;

/// `num/den` in lowest terms, with the factor `exp(exponent)`.
struct Factor {
    num: Poly,
    den: Poly,
    exponent: Expr,
}

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub(crate) trait InfiniteProductsContext {
    /// `Product(term, (k, a, oo))` where every factor is a rational function
    /// of `k`, which may have `(-1)**k` in it, times the exponential of
    /// another. `None` for other terms, where the partial products have no
    /// limit, and where that depends on parameters.
    fn infinite_product(&self, term: &Expr, k: &Expr, a: &Expr) -> Result<Option<Expr>>;
}

impl InfiniteProductsContext for crate::Context {
    fn infinite_product(&self, term: &Expr, k: &Expr, a: &Expr) -> Result<Option<Expr>> {
        if a.args().iter().any(is_nan) || matches!(a.node(), Node::Special(_)) {
            return Ok(None);
        }
        if let Some(f) = split(self, term, k, a)? {
            return value(self, &f, k, a);
        }
        paired(self, term, k, a)
    }
}

fn is_rational(c: &crate::Context, e: &Expr, k: &Expr) -> bool {
    c.is_expr_kind(e, std::slice::from_ref(k), ExprKind::RationalFunction) == Some(true)
}

fn has_float(e: &Expr) -> bool {
    crate::traverse::post_order(std::slice::from_ref(e))
        .iter()
        .any(|n| matches!(n.as_number(), Some(Number::Float(_))))
}

/// Whether `e` is zero, if that is known.
fn is_zero(c: &crate::Context, e: &Expr) -> Result<Option<bool>> {
    let e = c.expand_(e);
    if let Some(known) = facts(&e).zero() {
        return Ok(Some(known));
    }
    let e = c.simplify(&e, crate::build::simplify_settings::SimplifyOpts::default())?;
    Ok(facts(&e).zero())
}

/// The numerator and denominator of a term and its exponential part. `None`
/// for other terms, and when a factor is `0/0` at an index.
fn split(c: &crate::Context, term: &Expr, k: &Expr, a: &Expr) -> Result<Option<Factor>> {
    let mut rational = vec![];
    let mut exponents = vec![];
    for t in c.make_mul_args(term) {
        match t.node() {
            Node::Func(Func::Exp, args) if has(&t, k) && is_rational(c, &args[0], k) => {
                exponents.push(args[0].clone());
            }
            _ => rational.push(t),
        }
    }
    let rational = c.mul_(rational);
    if !is_rational(c, &rational, k) || has_float(term) {
        return Ok(None);
    }
    let (num, den) = c.as_numer_denom(&c.together_(&rational));
    let gens = std::slice::from_ref(k);
    let (num, den) = (c.poly_new(&num, gens, None)?, c.poly_new(&den, gens, None)?);
    if c.poly_as_expr(&num).is_zero() || c.poly_as_expr(&den).is_zero() {
        return Ok(None);
    }
    let whole_degree = c.poly_degree(&den, 0);
    let (low_num, low_den) = c.poly_cancel_include(&num, &den)?;
    if c.poly_degree(&low_den, 0) != whole_degree {
        for (root, _) in roots(c, &c.poly_quo(&den, &low_den)?)?.0 {
            if index_of(c, &root, a) != Some(false) {
                return Ok(None);
            }
        }
    }
    Ok(Some(Factor {
        num: low_num,
        den: low_den,
        exponent: c.add_(exponents),
    }))
}

/// The roots with their multiplicities, and whether these are all.
fn roots(c: &crate::Context, p: &Poly) -> Result<(Vec<(Expr, usize)>, bool)> {
    let raw = c.roots_poly(p, bela_polytools::roots::RootsOpts::default(), true)?;
    let mut found = vec![];
    let mut count = 0;
    for (r, m) in c.roots_merge(raw) {
        count += m as i64;
        found.push((r, m as usize));
    }
    let all = count == c.poly_degree(p, 0).unwrap_or(0);
    Ok((found, all))
}

/// Whether `r` is one of `a, a + 1, ...`, if that is known. A root that has
/// parameters and is no integer by assumption counts as general.
fn index_of(c: &crate::Context, r: &Expr, a: &Expr) -> Option<bool> {
    let d = c.expand_(&c.sub_(r, a));
    let known = facts(&d);
    if known.integer() == Some(false) || known.negative() == Some(true) {
        return Some(false);
    }
    if known.integer() == Some(true) && known.nonnegative() == Some(true) {
        return Some(true);
    }
    (d.as_number().is_none() && known.integer().is_none() && crate::assume::is_number(&d))
        .then_some(false)
}

fn value(c: &crate::Context, f: &Factor, k: &Expr, a: &Expr) -> Result<Option<Expr>> {
    let one = c.one();
    let (upper, all_upper) = roots(c, &f.num)?;
    let (lower, all_lower) = roots(c, &f.den)?;
    let infinite = |s: Special| Ok(Some(c.special(s)));
    let mut open = false;
    let (mut zero, mut pole) = (false, false);
    for (list, seen) in [(&upper, &mut zero), (&lower, &mut pole)] {
        for (r, _) in list {
            match index_of(c, r, a) {
                Some(true) => *seen = true,
                Some(false) => (),
                None => open = true,
            }
        }
    }
    if zero {
        // Every partial product from there on is zero.
        return Ok((!pole && !open).then(|| c.zero()));
    }
    let (n, m) = (
        c.poly_degree(&f.num, 0).unwrap_or(0),
        c.poly_degree(&f.den, 0).unwrap_or(0),
    );
    let (tops, bottoms) = (c.poly_all_coeffs(&f.num)?, c.poly_all_coeffs(&f.den)?);
    let plain = f.exponent.is_zero();
    if n != m {
        if pole || open || !plain {
            return Ok(None);
        }
        return if n < m {
            Ok(Some(c.zero()))
        } else {
            signed_infinity(c, f, k, a)
        };
    }
    let leading = c.div_(&tops[0], &bottoms[0]);
    if is_zero(c, &c.sub_(&leading, &one))? != Some(true) {
        if pole || open || !plain {
            return Ok(None);
        }
        let size = c.func_(Func::Abs, vec![leading.clone()]);
        let over = c.sub_(&size, &one);
        return if facts(&over).negative() == Some(true) {
            Ok(Some(c.zero()))
        } else if facts(&over).positive() == Some(true) {
            signed_infinity(c, f, k, a)
        } else if is_zero(c, &over)? == Some(true) {
            let growth = c.func_(Func::Re, vec![drift(c, &tops, &bottoms)?]);
            Ok((facts(&growth).negative() == Some(true)).then(|| c.zero()))
        } else {
            Ok(None)
        };
    }
    let sigma = c.expand_(&drift(c, &tops, &bottoms)?);
    let mut extra = one.clone();
    if !plain {
        // The terms -sigma/k of the exponent take away the growth N**sigma.
        let rest = c.add_(vec![f.exponent.clone(), c.div_(&sigma, k)]);
        let rest = c.expand_(&c.together_(&rest));
        let sum = c.summation1(&rest, k, a, &c.oo())?;
        if n_infinite(&sum) || crate::build::concrete::is_limits(&sum) || has(&sum, k) {
            return Ok(None);
        }
        let digamma = c.func_(Func::Polygamma, vec![c.zero(), a.clone()]);
        extra = c.exp_(&c.add_(vec![sum, c.mul_(vec![sigma, digamma])]))?;
    } else {
        match is_zero(c, &sigma)? {
            Some(true) => (),
            None => return Ok(None),
            Some(false) if pole || open => return Ok(None),
            Some(false) => {
                let growth = c.func_(Func::Re, vec![sigma]);
                return if facts(&growth).negative() == Some(true) {
                    Ok(Some(c.zero()))
                } else if facts(&growth).positive() == Some(true) {
                    signed_infinity(c, f, k, a)
                } else {
                    Ok(None)
                };
            }
        }
    }
    if !all_upper || !all_lower {
        return Ok(None);
    }
    if pole {
        return infinite(Special::ComplexInfinity);
    }
    let gammas = |list: &[(Expr, usize)]| {
        c.mul_(
            list.iter()
                .map(|(r, m)| {
                    let at = c.expand_(&c.sub_(a, r));
                    c.pow_(&c.func_(Func::Gamma, vec![at]), &c.int(*m as i64))
                })
                .collect(),
        )
    };
    let quotient = c.div_(&gammas(&lower), &gammas(&upper));
    Ok(Some(c.mul_(vec![extra, simplified(c, &quotient)?])))
}

/// `sigma`, the coefficient of `1/k` in the factor over its limit.
fn drift(c: &crate::Context, tops: &[Expr], bottoms: &[Expr]) -> Result<Expr> {
    if tops.len() < 2 {
        return Ok(c.zero());
    }
    Ok(c.sub_(
        &c.div_(&tops[1], &tops[0]),
        &c.div_(&bottoms[1], &bottoms[0]),
    ))
}

fn n_infinite(e: &Expr) -> bool {
    crate::traverse::post_order(std::slice::from_ref(e))
        .iter()
        .any(|n| {
            matches!(
                n.node(),
                Node::Special(
                    Special::Infinity
                        | Special::NegativeInfinity
                        | Special::ComplexInfinity
                        | Special::NaN
                )
            )
        })
}

/// `oo` or `-oo` for a product whose partial products grow without bound, if
/// the factors are positive in the end; without a limit it has no value.
fn signed_infinity(c: &crate::Context, f: &Factor, k: &Expr, a: &Expr) -> Result<Option<Expr>> {
    let factor = c.div_(&c.poly_as_expr(&f.num), &c.poly_as_expr(&f.den));
    let assumed = [(Fact::Integer, true), (Fact::Nonnegative, true)];
    let later = c.dummy(Some("d"), &assumed, None)?;
    let from = |start: &Expr| -> Result<bool> {
        let at = c.add_(vec![start.clone(), later.clone()]);
        let there = c.subs_(&factor, k, &at)?;
        Ok(facts(&c.factor(&there, &[])?).positive() == Some(true))
    };
    if from(a)? {
        return Ok(Some(c.oo()));
    }
    let Some(first) = a.as_number().and_then(|n| n.as_integer()?.to_i64()) else {
        return Ok(None);
    };
    // No root is beyond the bound of Cauchy.
    let mut last = first;
    for p in [&f.num, &f.den] {
        let coefficients = c.poly_all_coeffs(p)?;
        for e in &coefficients[1..] {
            let size = c.func_(Func::Abs, vec![c.div_(e, &coefficients[0])]);
            let bound = c.func_(Func::Ceiling, vec![size]);
            match bound.as_number().and_then(|n| n.as_integer()?.to_i64()) {
                Some(b) if b < MAX_SIGNS => last = last.max(b + 2),
                _ => return Ok(None),
            }
        }
    }
    let mut negative = false;
    for j in first..=last {
        let there = c.subs_(&factor, k, &c.int(j))?;
        let there = facts(&there);
        match (there.positive(), there.negative()) {
            (Some(true), _) if j < last => (),
            (_, Some(true)) if j < last => negative = !negative,
            (Some(true), _) => (),
            _ => return Ok(None),
        }
    }
    Ok(Some(if negative {
        c.special(Special::NegativeInfinity)
    } else {
        c.oo()
    }))
}

/// A gamma quotient by the reflection and recurrence formulas. These divide
/// by polynomials of the parameters where the quotient itself has no pole, so
/// the roots of these get their own values.
fn simplified(c: &crate::Context, quotient: &Expr) -> Result<Expr> {
    let simple = c.gammasimp(quotient)?;
    let simple = if crate::assume::is_number(&simple) {
        let shorter = c.simplify(
            &simple,
            crate::build::simplify_settings::SimplifyOpts::default(),
        )?;
        if c.count_ops(&shorter) < c.count_ops(&simple) {
            shorter
        } else {
            simple
        }
    } else {
        simple
    };
    if n_infinite(&simple) {
        return Ok(quotient.clone());
    }
    let (_, den) = c.as_numer_denom(&c.together_(&simple));
    let mut exceptions = vec![];
    for t in c.make_mul_args(&den) {
        let (base, _) = c.as_base_exp(&t);
        let mut parameters: Vec<Expr> = c.free_symbols(&base).into_iter().collect();
        if parameters.is_empty() || matches!(base.node(), Node::Func(Func::Gamma, _)) {
            continue;
        }
        crate::order::ordered(&mut parameters);
        let [x] = parameters.as_slice() else {
            return Ok(quotient.clone());
        };
        if c.is_expr_kind(&base, std::slice::from_ref(x), ExprKind::Polynomial) != Some(true) {
            return Ok(quotient.clone());
        }
        let (found, all) = roots(c, &c.poly_new(&base, std::slice::from_ref(x), None)?)?;
        if !all || found.len() > 4 {
            return Ok(quotient.clone());
        }
        for (r, _) in found {
            let there = c.relational(Compound::Equality, x, &r)?;
            if matches!(there.node(), Node::Special(Special::False)) {
                continue;
            }
            let at = c.gammasimp(&c.subs_(quotient, x, &r)?)?;
            if n_infinite(&at) {
                return Ok(quotient.clone());
            }
            if !exceptions.iter().any(|(_, w)| *w == there) {
                exceptions.push((at, there));
            }
        }
    }
    if exceptions.is_empty() {
        return Ok(simple);
    }
    exceptions.push((simple, c.boolean(true)));
    c.piecewise_new(exceptions, true)
}

/// A product with `(-1)**k` in its factors, taken two at a time. As the
/// factors tend to 1, the partial products with an odd number of them have
/// the same limit.
fn paired(c: &crate::Context, term: &Expr, k: &Expr, a: &Expr) -> Result<Option<Expr>> {
    let minus = c.int(-1);
    let alternating = |n: &Expr| match n.node() {
        Node::Pow([b, e]) => *b == minus && c.sub_(e, k).as_number().is_some_and(is_integer),
        _ => false,
    };
    let signs: Vec<Expr> = crate::traverse::post_order(std::slice::from_ref(term))
        .into_iter()
        .filter(|n| alternating(n))
        .collect();
    let Some(Number::Integer(first)) = a.as_number() else {
        return Ok(None);
    };
    if signs.is_empty() {
        return Ok(None);
    }
    let with = |sign: i64| {
        let values: ExprMap<Expr> = signs
            .iter()
            .map(|n| {
                let shift = c.sub_(&n.args()[1], k);
                (n.clone(), c.mul_(vec![c.int(sign), c.pow_(&minus, &shift)]))
            })
            .collect();
        c.xreplace_one(term, &values)
    };
    let sign = if first.is_even() { 1 } else { -1 };
    let (one, two) = (with(sign), with(-sign));
    for t in [&one, &two] {
        let Some(f) = split(c, t, k, a)? else {
            return Ok(None);
        };
        let (n, m) = (c.poly_all_coeffs(&f.num)?, c.poly_all_coeffs(&f.den)?);
        let same = is_zero(c, &c.sub_(&n[0], &m[0]))? == Some(true);
        if n.len() != m.len() || !same || !f.exponent.is_zero() {
            return Ok(None);
        }
    }
    let j = c.dummy(
        Some("j"),
        &[(Fact::Integer, true), (Fact::Nonnegative, true)],
        None,
    )?;
    let at = |t: &Expr, shift: i64| {
        let index = c.add_(vec![
            c.mul_(vec![c.int(2), j.clone()]),
            a.clone(),
            c.int(shift),
        ]);
        c.subs_(t, k, &index)
    };
    let pair = c.mul_(vec![at(&one, 0)?, at(&two, 1)?]);
    match split(c, &pair, &j, &c.zero())? {
        Some(f) => value(c, &f, &j, &c.zero()),
        None => Ok(None),
    }
}

fn is_integer(n: &Number) -> bool {
    matches!(n, Number::Integer(_))
}
