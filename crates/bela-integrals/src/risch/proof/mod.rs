//! Proofs that an integral is not elementary.
//!
//! [`super::integrate`] follows SymPy's Risch algorithm, which builds its tower
//! with logarithms and exponentials only and gives up on many integrands. This
//! module doesn't look for an integral. It proves that there is none, for more
//! integrands: with trigonometric, hyperbolic, and inverse functions, symbolic
//! powers, roots, and special functions such as `erf`, `Ei`, and `expint`.
//!
//! - [`field`]: exact rational functions over `Q(I)`;
//! - [`linear`]: linear relations with constants;
//! - [`tower`]: monomials that are proved to be independent;
//! - [`equation`]: all solutions of a Risch differential equation;
//! - [`decide`]: the conditions for an elementary integral;
//! - [`graded`], [`exponent`], [`rewrite`]: from an expression to a tower;
//! - this module: substitutions, and the check of what was rewritten.
//!
//! What a proof says: no function made from the ones in the integrand and
//! elementary ones is an antiderivative of it, for algebraically independent
//! values of the parameters. For special values there can be one: `x**m*exp(x)`
//! has one for `m = 2`. A symbol that is declared to be an integer stands for
//! special values only, so there is no proof with one. Where the integrand has
//! several branches (`sqrt(x**2)`), it is proved for one of them.
//!
//! Constants whose relations aren't certain (`exp(a)`, `a**m`, `sqrt(a**2)`) end
//! the attempt as well, see [`rewrite`].
//!
//! Every step that isn't certain ends the attempt. An independent check at
//! some points compares the integrand with what it was rewritten to, so that a
//! proof is one for the integrand itself, on the branches of its functions
//! near these points.
mod decide;
mod equation;
mod exponent;
mod field;
mod graded;
mod linear;
mod memo;
mod rewrite;
mod tower;

#[cfg(test)]
mod tests;

use std::collections::BTreeMap;

use bela_polys::rings::SPoly;
use num_complex::Complex64;
use num_rational::BigRational;

pub(crate) use decide::Obstruction;
use decide::{Radical, Verdict};
use field::{El, R, Refusal};
use graded::{Graded, Roots};
pub(crate) use memo::clear as clear_memo;
use rewrite::Builder;
use tower::Kind;

use crate::expr::{Context, Expr, Func, Node};
use crate::hash::ExprMap;
use crate::number::Number;
#[allow(unused_imports)]
use crate::prelude::*;
use crate::traverse::{has as contains, post_order};

/// The work for one integrand.
pub(crate) const WORK: u64 = 10_000_000;

/// The largest integrand.
const NODES: usize = 300;

/// The most substitutions one after the other, and all that are tried.
const DEPTH: usize = 2;
const FORMS: usize = 12;

/// The integrand after the substitution `x = old(new)`, times its derivative.
#[derive(Clone)]
struct Form {
    integrand: Expr,
    variable: Expr,
    old: Expr,
    depth: usize,
}

/// Why `f` has no elementary integral, or why that isn't proved.
pub(crate) fn not_elementary(c: &Context, f: &Expr, x: &Expr) -> Result<Obstruction, Refusal> {
    not_elementary_within(c, f, x, WORK)
}

/// [`not_elementary`] with at most `limit` units of work.
pub(crate) fn not_elementary_within(
    c: &Context,
    f: &Expr,
    x: &Expr,
    limit: u64,
) -> Result<Obstruction, Refusal> {
    let limit = limit.min(WORK);
    memo::known(f, x, limit, || proved(c, f, x, limit))
}

fn proved(c: &Context, f: &Expr, x: &Expr, limit: u64) -> Result<Obstruction, Refusal> {
    if post_order(std::slice::from_ref(f)).len() > NODES {
        return Err("the integrand is too large");
    }
    let found = crate::rule_based::within(limit, || attempts(c, f, x));
    let failed = crate::build::take_pending_error().is_some();
    match found {
        Some(Ok(_)) if failed => Err("a function has no value"),
        Some(found) => found,
        None => Err(field::WORK),
    }
}

fn attempts(c: &Context, f: &Expr, x: &Expr) -> Result<Obstruction, Refusal> {
    let mut forms = vec![Form {
        integrand: f.clone(),
        variable: x.clone(),
        old: x.clone(),
        depth: 0,
    }];
    let mut next = 0;
    let mut reason = None;
    while let Some(form) = forms.get(next).cloned() {
        next += 1;
        match attempt(c, f, x, &form) {
            Ok(found) => return Ok(found),
            Err(e) => {
                let _ = crate::build::take_pending_error();
                reason.get_or_insert(e);
            }
        }
        if form.depth < DEPTH {
            forms.extend(substitutions(c, &form));
            forms.truncate(FORMS);
        }
    }
    Err(reason.unwrap_or("there is no attempt"))
}

fn attempt(c: &Context, f: &Expr, x: &Expr, form: &Form) -> Result<Obstruction, Refusal> {
    let mut b = Builder::new(c, &form.variable)?;
    let g = b.build(&form.integrand)?;
    let found = parts(&b, &g)?;
    if !agrees(&b, &g, f, x, form)? {
        return Err("the integrand doesn't agree with its rewritten form");
    }
    Ok(found)
}

/// A proof for one of the parts of `g` with different radicals.
fn parts(b: &Builder, g: &Graded) -> Result<Obstruction, Refusal> {
    if let Some(v) = b.hypertranscendental
        && g.0.values().any(|e| e.has(v))
    {
        // Let `y` be the function, in no derivative. In an integral
        // `v + sum(c*log(u))` the highest derivative of `y` would give the next
        // one in the integrand, so there is none, and not even `y` itself.
        return Ok(Obstruction::Hypertranscendental);
    }
    let vars = b.tower.variables();
    // A radical of constants is a constant factor.
    let mut by_root: BTreeMap<(Roots, Roots), El> = BTreeMap::new();
    for (roots, e) in &g.0 {
        let split = roots
            .iter()
            .cloned()
            .partition(|(p, _)| decide::has_any(&b.primes[*p].poly, &vars));
        by_root.insert(split, e.clone());
    }
    let mut reason = "no step excludes an elementary integral";
    for ((roots, _), e) in &by_root {
        let verdict = if roots.is_empty() {
            b.tower.decide(vars.len(), None, e)
        } else {
            decide_with_roots(b, roots, e)
        };
        match verdict {
            Ok(Verdict::NotElementary(o)) => return Ok(o),
            Ok(Verdict::Open(e)) | Err(e) => reason = e,
        }
    }
    Err(reason)
}

/// A proof for the product of `roots` times `e`. A root of an exponential is an
/// exponential itself, and takes its place in the tower.
fn decide_with_roots(b: &Builder, roots: &Roots, e: &El) -> R<Verdict> {
    let mut tower = b.tower.clone();
    let mut e = e.clone();
    let mut left: Vec<(SPoly, BigRational)> = vec![];
    for (p, n) in roots {
        left.push((field::lifted(&b.primes[*p].poly, &tower.ring)?, n.clone()));
    }
    for at in 0..tower.monomials.len() {
        let v = tower.monomials[at].var;
        let generator = SPoly::generator(&tower.ring, v);
        let Some(i) = left.iter().position(|(p, _)| *p == generator) else {
            continue;
        };
        if tower.monomials[at].kind != Kind::Exponential {
            continue;
        }
        let (_, n) = left.remove(i);
        let (Ok(k), Ok(q)) = (i64::try_from(n.numer()), usize::try_from(n.denom())) else {
            return Err("an exponent is too large");
        };
        if q > 12 {
            return Err("an exponent is too large");
        }
        tower = tower.with_root(at, q)?;
        e = e.spread(v, q)?.mul(&El::var(&tower.ring, v).pow(k)?)?;
        for (p, _) in &mut left {
            *p = field::spread(p, v, q);
        }
    }
    if left.is_empty() {
        return tower.decide(tower.monomials.len(), None, &e);
    }
    let mut twist = tower.zero();
    for (p, n) in &left {
        twist = twist.add(&tower.dlog(p)?.mul(&tower.rational(n)?)?)?;
    }
    tower.decide_radical(&Radical { roots: left, twist }, &e)
}

/// Whether `g` is the integrand at three points near to each other. Two
/// analytic functions that are different agree only at isolated points.
fn agrees(b: &Builder, g: &Graded, f: &Expr, x: &Expr, form: &Form) -> R<bool> {
    let c = b.c;
    let rewritten = b.graded_expr(g)?;
    let slope = derivative(&form.old, &form.variable)?;
    let mut symbols: Vec<Expr> = c.free_symbols(f).into_iter().collect();
    symbols.retain(|s| s != x);
    symbols.sort_by_cached_key(crate::order::sort_key);
    let q = |p: i64, q: i64| c.div_(&c.int(p), &c.int(q));
    const PARAMETERS: [(i64, i64); 12] = [
        (11, 13),
        (17, 12),
        (23, 19),
        (7, 11),
        (29, 23),
        (13, 17),
        (19, 16),
        (5, 7),
        (31, 37),
        (37, 31),
        (41, 53),
        (43, 29),
    ];
    // Real and imaginary part, in units of 1/20.
    const POINTS: [(i64, i64); 7] = [
        (26, 0),
        (7, 0),
        (-13, 0),
        (9, 15),
        (43, -7),
        (-31, 5),
        (61, 0),
    ];
    for turn in 0..4_usize {
        let mut at: ExprMap<Expr> = ExprMap::default();
        for (i, s) in symbols.iter().enumerate() {
            let (n, d) = PARAMETERS[(i + 5 * turn) % PARAMETERS.len()];
            // The symbols differ also where there are many.
            let n = n + 60 * (i / PARAMETERS.len()) as i64;
            let sign = if crate::assume::facts(s).negative() == Some(true) {
                -1
            } else {
                1
            };
            at.insert(s.clone(), q(sign * n, if turn == 3 { 5 * d } else { d }));
        }
        for (re, im) in POINTS {
            let same = (0..3).all(|near| {
                let point = c.add2_(
                    &q(8 * re + near, 160),
                    &c.mul_(vec![c.imaginary_unit(), q(im, 20)]),
                );
                let mut there = at.clone();
                there.insert(form.variable.clone(), point);
                let mut before = at.clone();
                before.insert(x.clone(), c.xreplace_one(&form.old, &there));
                let value = |e: &Expr, at: &ExprMap<Expr>| -> Option<Complex64> {
                    let e = c.xreplace_one(e, at);
                    let value = crate::numeric::complex_value_evalf(c, &e);
                    let failed = crate::build::take_pending_error().is_some();
                    value.filter(|v| !failed && v.is_finite() && v.norm() > 1e-12)
                };
                let (Some(a), Some(s), Some(b)) = (
                    value(f, &before),
                    value(&slope, &there),
                    value(&rewritten, &there),
                ) else {
                    return false;
                };
                (a * s - b).norm() <= 1e-9 * b.norm()
            });
            if same {
                return Ok(true);
            }
        }
    }
    Ok(false)
}

fn derivative(e: &Expr, x: &Expr) -> R<Expr> {
    let d = crate::diff::diff(e, x).map_err(|_| "a derivative isn't known")?;
    if crate::build::take_pending_error().is_some() {
        return Err("a derivative isn't known");
    }
    Ok(d)
}

/// `(a, b)` for `a*x + b` with constants, `a` not zero.
fn line(c: &Context, e: &Expr, x: &Expr) -> Option<(Expr, Expr)> {
    let coefficients = c.linear_coeffs(e, std::slice::from_ref(x))?;
    let [a, b] = &coefficients[..] else {
        return None;
    };
    (!a.is_zero() && !contains(a, x) && !contains(b, x)).then(|| (a.clone(), b.clone()))
}

/// Substitutions that take the root of a linear function, or an inverse
/// trigonometric or hyperbolic one, as the variable.
fn substitutions(c: &Context, form: &Form) -> Vec<Form> {
    let x = &form.variable;
    let nodes = post_order(std::slice::from_ref(&form.integrand));
    let mut found = vec![];
    let mut roots: Vec<(Expr, i64)> = vec![];
    for e in &nodes {
        let Node::Pow([b, n]) = e.node() else {
            continue;
        };
        let Some(Number::Rational(_)) = n.as_number() else {
            continue;
        };
        let Some(n) = n.as_number().and_then(Number::to_big_rational) else {
            continue;
        };
        let Ok(d) = i64::try_from(n.denom()) else {
            continue;
        };
        if !contains(b, x) || d > 12 {
            continue;
        }
        match roots.iter_mut().find(|(a, _)| a == b) {
            Some((_, k)) => *k = num_integer::lcm(*k, d),
            None => roots.push((b.clone(), d)),
        }
    }
    let Ok(new) = c.dummy(Some("u"), &[], None) else {
        return found;
    };
    let mut push = |atom: Option<&Expr>, old: Expr| {
        let integrand = match atom {
            Some(a) => {
                let map: ExprMap<Expr> = [(a.clone(), new.clone())].into_iter().collect();
                c.xreplace_one(&form.integrand, &map)
            }
            None => form.integrand.clone(),
        };
        let map: ExprMap<Expr> = [(x.clone(), old.clone())].into_iter().collect();
        let Ok(slope) = derivative(&old, &new) else {
            return;
        };
        let integrand = c.mul_(vec![c.xreplace_one(&integrand, &map), slope]);
        let before = c.xreplace_one(&form.old, &map);
        if crate::build::take_pending_error().is_none() {
            found.push(Form {
                integrand,
                variable: new.clone(),
                old: before,
                depth: form.depth + 1,
            });
        }
    };
    for e in &nodes {
        let Node::Func(f, args) = e.node() else {
            continue;
        };
        let inverse = match f {
            Func::Asin => Func::Sin,
            Func::Acos => Func::Cos,
            Func::Asec => Func::Sec,
            Func::Acsc => Func::Csc,
            Func::Asinh => Func::Sinh,
            Func::Acosh => Func::Cosh,
            Func::Asech => Func::Sech,
            Func::Acsch => Func::Csch,
            Func::Atan if !roots.is_empty() => Func::Tan,
            Func::Acot if !roots.is_empty() => Func::Cot,
            Func::Atanh if !roots.is_empty() => Func::Tanh,
            Func::Acoth if !roots.is_empty() => Func::Coth,
            _ => continue,
        };
        if let Some((a, b)) = line(c, &args[0], x) {
            let value = c.func_(inverse, vec![new.clone()]);
            push(Some(e), c.div_(&c.sub_(&value, &b), &a));
        }
    }
    let lines: Vec<(Expr, Expr, i64)> = roots
        .iter()
        .filter_map(|(e, n)| line(c, e, x).map(|(a, b)| (a, b, *n)))
        .collect();
    for (a, b, n) in &lines {
        push(None, c.div_(&c.sub_(&c.pow_(&new, &c.int(*n)), b), a));
    }
    if let [(a, b, 2), (d, e, 2), ..] = &lines[..] {
        // `new**2 = (a*x + b)/(d*x + e)`.
        let square = c.pow_(&new, &c.int(2));
        let n = c.sub_(&c.mul_(vec![e.clone(), square.clone()]), b);
        let below = c.sub_(a, &c.mul_(vec![d.clone(), square]));
        push(None, c.div_(&n, &below));
    }
    found
}
