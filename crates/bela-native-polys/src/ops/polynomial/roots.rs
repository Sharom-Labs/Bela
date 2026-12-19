//! `P.roots(domain=, max_count=, form=)`, `P.count_roots(domain=, unique=)`
//! and `PolynomialRoot(P, index=k)`.
//!
//! Roots come with their multiplicities in the native order (real roots
//! ascending, then complex roots by real part, then imaginary part; see
//! `bela_polytools::rootof::native_order`). A factor without a radical
//! form contributes `PolynomialRoot`s (the engine's `CRootOf`). The roots
//! of each irreducible factor are isolated once (`rootof_native_roots`).
//! Counting uses Sturm sequences on the square-free factors.
use num_rational::BigRational;
use bela_core::set_node::{is_false, is_true};
use bela_core::{Compound, Context, Error, Expr, Node, Number};
use bela_polytools::poly::Poly;
use bela_polytools::prelude::*;
use bela_polytools::roots::RootsOpts;

use super::view::{self, Polynomial};
use crate::convention::{Choice, Convention, choice};
use crate::op::{Lit, Op, Ty, kwonly, kwonly_required, pos};
use crate::{Args, Ctx, Result, Value};

fn nonzero_univariate(c: &Ctx<'_>, p: &Polynomial, what: &str) -> Result<Poly> {
    p.univariate(what)?;
    let poly = p.poly(c.core)?;
    if c.core.poly_is_zero(&poly) {
        return Err(Error::InvalidArgument(
            "the zero polynomial vanishes everywhere; it has no finite set of roots".into(),
        )
        .into());
    }
    Ok(poly)
}

fn degree(c: &Context, f: &Poly) -> usize {
    c.poly_degree(f, 0).unwrap_or(0).max(0) as usize
}

fn rational_ground(f: &Poly) -> bool {
    matches!(
        f.dom,
        bela_polys::domain::Dom::ZZ | bela_polys::domain::Dom::QQ
    )
}

static FORM: Convention = Convention {
    keyword: "form",
    choices: &[
        Choice {
            canonical: "auto",
            synonyms: &[],
            meaning: "radicals where they exist, otherwise PolynomialRoot",
        },
        Choice {
            canonical: "radicals",
            synonyms: &[],
            meaning: "radicals (raises when none are found)",
        },
        Choice {
            canonical: "trig",
            synonyms: &[],
            meaning: "three real cubic roots with real cosines, otherwise as auto",
        },
        Choice {
            canonical: "polynomial_root",
            synonyms: &[],
            meaning: "every irrational root as a PolynomialRoot",
        },
    ],
};

#[derive(Clone, Copy, PartialEq)]
enum Form {
    Auto,
    Radicals,
    Trig,
    PolynomialRoot,
}

fn form(c: &Ctx<'_>, a: &Args, index: usize) -> Result<Form> {
    Ok(match choice(c, a, index)?.canonical {
        "auto" => Form::Auto,
        "radicals" => Form::Radicals,
        "trig" => Form::Trig,
        _ => Form::PolynomialRoot,
    })
}

/// The roots of an irreducible factor in `form` (only the real ones when
/// `real`; membership in a region is checked later).
fn factor_roots(c: &Context, f: &Poly, form: Form, real: bool) -> Result<Vec<Expr>> {
    let d = degree(c, f);
    if form != Form::PolynomialRoot || d == 1 {
        let opts = RootsOpts {
            trig: form == Form::Trig,
            ..RootsOpts::default()
        };
        let found = c.roots_poly(f, opts, true)?.result;
        if found.iter().map(|(_, k)| k).sum::<usize>() == d {
            return Ok(found.into_iter().map(|(r, _)| r).collect());
        }
        if form == Form::Radicals {
            return Err(Error::InvalidArgument(format!(
                "no radical form found for the roots of {}; use form='auto' or \
                 form='polynomial_root'",
                bela_core::display::to_str(&c.poly_as_expr(f))
            ))
            .into());
        }
    }
    if !rational_ground(f) {
        return Err(Error::NotImplemented(format!(
            "no closed form for the roots of {} with these coefficients",
            bela_core::display::to_str(&c.poly_as_expr(f))
        ))
        .into());
    }
    Ok(c.rootof_native_roots(f, real)?)
}

/// Every distinct root of `poly` with its multiplicity, in native order:
/// only those in `domain` (`None`: all), the first `max_count` of them.
fn ordered_roots(
    c: &Context,
    poly: &Poly,
    domain: Option<&Expr>,
    max_count: Option<usize>,
    form: Form,
) -> Result<Vec<(Expr, usize)>> {
    // A real region needs only the real roots isolated.
    let real = domain.is_some_and(|s| {
        matches!(s.node(), Node::Compound(Compound::Reals, _)) || c.iv(s).is_some()
    });
    let (_, factors) = c.poly_factor_list(poly)?;
    let mut out: Vec<(Expr, usize)> = Vec::new();
    for (f, m) in factors {
        for r in factor_roots(c, &f, form, real)? {
            if let Some(s) = domain
                && !member(c, s, &r)?
            {
                continue;
            }
            match out.iter_mut().find(|(q, _)| *q == r) {
                Some(entry) => entry.1 += m,
                None => out.push((r, m)),
            }
        }
    }
    let roots: Vec<Expr> = out.iter().map(|(r, _)| r.clone()).collect();
    // Roots with symbols in them (coefficients with parameters) have no
    // numeric order; they stay in the order found.
    let order = if roots.iter().any(|r| !c.free_symbols_sorted(r).is_empty()) {
        (0..roots.len()).collect()
    } else {
        c.native_root_order(&roots)?
    };
    let mut sorted: Vec<(Expr, usize)> = order.into_iter().map(|i| out[i].clone()).collect();
    if let Some(n) = max_count {
        sorted.truncate(n);
    }
    Ok(sorted)
}

/// Whether `root` lies in `domain`; an undecidable membership raises.
fn member(c: &Context, domain: &Expr, root: &Expr) -> Result<bool> {
    let answer = c.set_contains(domain, root)?;
    if is_true(&answer) {
        return Ok(true);
    }
    if is_false(&answer) {
        return Ok(false);
    }
    Err(Error::InvalidArgument(format!(
        "cannot decide whether the root {} lies in {}",
        bela_core::display::to_str(root),
        bela_core::display::to_str(domain)
    ))
    .into())
}

fn domain(c: &Ctx<'_>, a: &Args, i: usize) -> Result<Option<Expr>> {
    let v = a.value(i);
    if v.is_none() {
        return Ok(None);
    }
    let set = c.convert(&v)?;
    if !bela_core::set_node::is_set(&set) {
        return Err(Error::Type("domain must be a set, such as Reals".into()).into());
    }
    Ok(match set.node() {
        Node::Compound(bela_core::Compound::Complexes, _) => None,
        _ => Some(set),
    })
}

pub static ROOTS: Op = Op::method(
    "Polynomial.roots",
    "sympy_bela.Polynomial.roots",
    "Polynomial",
    &[
        pos("self", Ty::Any),
        kwonly("domain", Ty::Any, Lit::None),
        kwonly("max_count", Ty::Any, Lit::None),
        kwonly("form", Ty::Any, Lit::Str("auto")),
    ],
    Ty::Any,
    |c, a| {
        let p = view::this(a)?;
        let poly = nonzero_univariate(c, p, "roots()")?;
        let domain = domain(c, a, 1)?;
        let max_count = match a.value(2) {
            Value::None => None,
            Value::Int(n) => Some(n.to_i64().filter(|n| *n >= 0).ok_or_else(|| {
                Error::InvalidArgument("max_count must be a nonnegative integer or None".into())
            })? as usize),
            _ => {
                return Err(
                    Error::Type("max_count must be a nonnegative integer or None".into()).into(),
                );
            }
        };
        let form = form(c, a, 3)?;
        let roots = ordered_roots(c.core, &poly, domain.as_ref(), max_count, form)?;
        Ok(Value::Dict(
            roots
                .into_iter()
                .map(|(r, k)| (Value::Expr(r), Value::int(k as i64)))
                .collect(),
        ))
    },
)
.conventions(&[&FORM]);

fn rational(e: &Expr) -> Option<BigRational> {
    match e.as_number()? {
        Number::Integer(i) => Some(BigRational::from_integer(i.to_big())),
        Number::Rational(r) => Some(BigRational::new_raw(r.numer().to_big(), r.denom().to_big())),
        _ => None,
    }
}

/// A finite endpoint as a rational bound; `None` for an infinite one.
fn endpoint(e: &Expr) -> Option<Option<BigRational>> {
    if bela_core::set_node::is_oo(e) || bela_core::set_node::is_neg_oo(e) {
        Some(None)
    } else {
        rational(e).map(Some)
    }
}

/// The multiplicity of `a` as a root of `poly`, from its square-free factors.
fn multiplicity_at(c: &Context, factors: &[(Poly, usize)], a: &Expr) -> Result<usize> {
    let mut n = 0;
    for (f, k) in factors {
        let value = match c.poly_eval(f, 0, a)? {
            Err(value) => value,
            Ok(p) => c.poly_as_expr(&p),
        };
        if value.as_number().is_some_and(|v| v.is_zero()) {
            n += k;
        }
    }
    Ok(n)
}

pub static COUNT_ROOTS: Op = Op::method(
    "Polynomial.count_roots",
    "sympy_bela.Polynomial.count_roots",
    "Polynomial",
    &[
        pos("self", Ty::Any),
        kwonly("domain", Ty::Any, Lit::None),
        kwonly_required("unique", Ty::Any),
    ],
    Ty::Any,
    |c, a| {
        let p = view::this(a)?;
        let Value::Bool(unique) = a.value(2) else {
            return Err(Error::Type(
                "count_roots(): unique must be True (each root once) or False (with \
                 multiplicity)"
                    .into(),
            )
            .into());
        };
        let poly = nonzero_univariate(c, p, "count_roots()")?;
        let weight = |k: usize| if unique { 1 } else { k };
        let domain = domain(c, a, 1)?;
        // Keep exact Sturm counting for rational intervals. For other
        // domains use the same root membership and multiplicities as roots(),
        // including unions whose overlap must not be counted twice.
        let interval = domain.as_ref().and_then(|domain| {
            if !rational_ground(&poly) {
                return None;
            }
            let iv = c.core.iv(domain)?;
            let (lo, hi) = (endpoint(&iv.start)?, endpoint(&iv.end)?);
            Some((iv, lo, hi))
        });
        if let Some(domain) = &domain
            && interval.is_none()
        {
            let roots = ordered_roots(c.core, &poly, Some(domain), None, Form::Auto)?;
            let count: usize = roots.into_iter().map(|(_, m)| weight(m)).sum();
            return Ok(Value::int(count as i64));
        }
        let (_, factors) = c.core.poly_sqf_list_pub(&poly)?;
        let Some((iv, lo, hi)) = interval else {
            let n: usize = factors
                .iter()
                .map(|(f, k)| weight(*k) * degree(c.core, f))
                .sum();
            return Ok(Value::int(n as i64));
        };
        let bound = |b: &Option<BigRational>| b.clone().map(|r| (r, None));
        let (lo_bound, hi_bound) = (bound(&lo), bound(&hi));
        let mut n = 0usize;
        for (f, k) in &factors {
            let distinct = c
                .core
                .poly_count_roots(f, lo_bound.as_ref(), hi_bound.as_ref())?;
            n += weight(*k) * distinct.max(0) as usize;
        }
        // Sturm counts the closed interval; remove roots on open ends.
        let at = |a: &Expr| -> Result<usize> {
            let k = multiplicity_at(c.core, &factors, a)?;
            Ok(if unique { k.min(1) } else { k })
        };
        if iv.lo && lo.is_some() {
            n -= at(&iv.start)?;
        }
        if iv.ro && hi.is_some() && iv.end != iv.start {
            n -= at(&iv.end)?;
        }
        Ok(Value::int(n as i64))
    },
);

pub static POLYNOMIAL_ROOT: Op = Op::function(
    "native.PolynomialRoot",
    "sympy_bela.PolynomialRoot",
    &[pos("polynomial", Ty::Any), pos("index", Ty::Int)],
    Ty::Any,
    |c, a| {
        let source = a.value(0);
        let poly = match view::get(&source) {
            Some(p) => nonzero_univariate(c, p, "PolynomialRoot")?,
            None => {
                let e = c.convert(&source)?;
                let vars = c.core.free_symbols_sorted(&e);
                if vars.len() != 1 {
                    return Err(Error::InvalidArgument(format!(
                        "PolynomialRoot needs a polynomial in one variable, not {}",
                        bela_core::display::to_str(&e)
                    ))
                    .into());
                }
                let p = c.core.poly_new(&e, &vars, None)?;
                if c.core.poly_is_zero(&p) {
                    return Err(Error::InvalidArgument(
                        "the zero polynomial has no indexed roots".into(),
                    )
                    .into());
                }
                p
            }
        };
        let index = a.integer(c, 1)?;
        let roots = ordered_roots(c.core, &poly, None, None, Form::PolynomialRoot)?;
        let k = index
            .to_i64()
            .filter(|k| *k >= 0 && (*k as usize) < roots.len())
            .ok_or_else(|| {
                Error::Index(format!(
                    "root index {index} is out of range: this polynomial has {} distinct roots \
                     (indices 0 to {})",
                    roots.len(),
                    roots.len().saturating_sub(1)
                ))
            })?;
        Ok(Value::Expr(roots[k as usize].0.clone()))
    },
);
