//! `sympy.polys.rootisolation`: Sturm sequences, root bounds, and the
//! isolation, refinement and counting of real and complex roots of
//! univariate dense polynomials. The bounds and interval endpoints are
//! elements of `QQ`; `blackbox=True` gives interval objects (the host's
//! `RealInterval`/`ComplexInterval`, [`crate::Host::root_interval`]).
#![allow(clippy::type_complexity)]

#[allow(unused_imports)]
use crate::ValueExt as _;
#[allow(unused_imports)]
use crate::{CtxPolysExt as _, HostPolysExt as _, ValueExt as _};
use num_rational::BigRational;
use bela_polys::domain::{Coef, Dom, PResult};
use bela_polys_roots::{self as ri, ComplexInterval, Exclude, RealInterval};

use super::{Either, IntoVal, coef_in, dfn, map_items};
use crate::context::Ctx;
use crate::error::Result;
use crate::value::Value;

/// A rational argument (`eps`, `inf`, `sup`, an endpoint).
fn rat(ctx: &Ctx<'_>, x: &Option<Value>) -> Result<Option<BigRational>> {
    let Some(x) = x.as_ref().filter(|x| !x.is_none()) else {
        return Ok(None);
    };
    Ok(Some(rat1(ctx, x)?))
}

fn rat1(ctx: &Ctx<'_>, x: &Value) -> Result<BigRational> {
    match coef_in(ctx, x, &Dom::QQ)? {
        Coef::Rat(q) => Ok(q),
        Coef::Int(n) => Ok(BigRational::from_integer(n)),
        _ => unreachable!("an element of QQ"),
    }
}

/// A complex point `(re, im)`.
fn point(ctx: &Ctx<'_>, x: &Option<Value>) -> Result<Option<ri::Point>> {
    let Some(x) = x.as_ref().filter(|x| !x.is_none()) else {
        return Ok(None);
    };
    let xs = map_items(ctx, x, |c| rat1(ctx, c))?;
    let mut it = xs.into_iter();
    match (it.next(), it.next()) {
        (Some(re), Some(im)) => Ok(Some((re, im))),
        _ => Err(crate::error::NativeError::Core(bela_core::Error::Index(
            "tuple index out of range".into(),
        ))),
    }
}

/// An element of `QQ`.
pub struct Q(pub BigRational);

impl IntoVal for Q {
    fn val(self, _: &Ctx<'_>, _: Option<&Dom>) -> Result<Value> {
        Ok(Value::element(&Dom::QQ, Coef::Rat(self.0)))
    }
}

fn q2(i: ri::Interval) -> (Q, Q) {
    (Q(i.0), Q(i.1))
}

fn qp(p: ri::Point) -> (Q, Q) {
    (Q(p.0), Q(p.1))
}

fn rect((a, b): (ri::Point, ri::Point)) -> ((Q, Q), (Q, Q)) {
    (qp(a), qp(b))
}

/// `{polynomial index: multiplicity}`.
struct Indices(ri::Indices);

impl IntoVal for Indices {
    fn val(self, _: &Ctx<'_>, _: Option<&Dom>) -> Result<Value> {
        Ok(Value::Dict(
            self.0
                .into_iter()
                .map(|(k, v)| (Value::int(k as i64), Value::int(v as i64)))
                .collect(),
        ))
    }
}

/// An isolating interval object (`blackbox=True`).
struct Boxed<T>(T);

impl IntoVal for Boxed<RealInterval> {
    fn val(self, ctx: &Ctx<'_>, _: Option<&Dom>) -> Result<Value> {
        ctx.host.root_interval(ri::RootInterval::Real(self.0))
    }
}

impl IntoVal for Boxed<ComplexInterval> {
    fn val(self, ctx: &Ctx<'_>, _: Option<&Dom>) -> Result<Value> {
        ctx.host.root_interval(ri::RootInterval::Complex(self.0))
    }
}

enum Reals {
    Plain(Vec<(Q, Q)>),
    Boxes(Vec<Boxed<RealInterval>>),
}

impl IntoVal for Reals {
    fn val(self, ctx: &Ctx<'_>, out: Option<&Dom>) -> Result<Value> {
        match self {
            Reals::Plain(v) => v.val(ctx, out),
            Reals::Boxes(v) => v.val(ctx, out),
        }
    }
}

enum Complexes {
    Plain(Vec<((Q, Q), (Q, Q))>),
    Boxes(Vec<Boxed<ComplexInterval>>),
}

impl IntoVal for Complexes {
    fn val(self, ctx: &Ctx<'_>, out: Option<&Dom>) -> Result<Value> {
        match self {
            Complexes::Plain(v) => v.val(ctx, out),
            Complexes::Boxes(v) => v.val(ctx, out),
        }
    }
}

fn reals_sqf(
    f: &[Coef],
    k: &Dom,
    eps: &Option<BigRational>,
    inf: &Option<BigRational>,
    sup: &Option<BigRational>,
    fast: bool,
    blackbox: bool,
) -> PResult<Reals> {
    Ok(if blackbox {
        Reals::Boxes(
            ri::dup_isolate_real_roots_sqf_blackbox(
                f,
                k,
                eps.as_ref(),
                inf.as_ref(),
                sup.as_ref(),
                fast,
            )?
            .into_iter()
            .map(Boxed)
            .collect(),
        )
    } else {
        Reals::Plain(
            ri::dup_isolate_real_roots_sqf(f, k, eps.as_ref(), inf.as_ref(), sup.as_ref(), fast)?
                .into_iter()
                .map(q2)
                .collect(),
        )
    })
}

fn complexes_sqf(
    f: &[Coef],
    k: &Dom,
    eps: &Option<BigRational>,
    inf: &Option<BigRational>,
    sup: &Option<BigRational>,
    blackbox: bool,
) -> PResult<Complexes> {
    Ok(if blackbox {
        Complexes::Boxes(
            ri::dup_isolate_complex_roots_sqf_blackbox(
                f,
                k,
                eps.as_ref(),
                inf.as_ref(),
                sup.as_ref(),
            )?
            .into_iter()
            .map(Boxed)
            .collect(),
        )
    } else {
        Complexes::Plain(
            ri::dup_isolate_complex_roots_sqf(f, k, eps.as_ref(), inf.as_ref(), sup.as_ref())?
                .into_iter()
                .map(rect)
                .collect(),
        )
    })
}

/// `exclude=`: `True` (the bisection lines) or the names of the sides.
fn exclude_arg(ctx: &Ctx<'_>, x: Option<Value>) -> Result<Option<Vec<String>>> {
    match x.filter(|x| !x.is_none()) {
        None => Ok(None),
        Some(Value::Bool(b)) => Ok(b.then(|| vec!["__bisection__".into()])),
        Some(x) => {
            let xs = match &x {
                Value::List(xs) | Value::Tuple(xs) | Value::Set(xs) => xs.clone(),
                x => ctx.host.iter_items(x, false)?.unwrap_or_default(),
            };
            xs.iter()
                .map(|s| ctx.string(s, "exclude"))
                .collect::<Result<_>>()
                .map(Some)
        }
    }
}

type Basis = Vec<num_bigint::BigInt>;

/// `dup_isolate_real_roots`: `((a, b), k)` per root, with `basis` the
/// square-free factor `((a, b), k, basis)`.
fn isolate_real(
    f: &[Coef],
    k: &Dom,
    eps: Option<BigRational>,
    inf: Option<BigRational>,
    sup: Option<BigRational>,
    basis: bool,
    fast: bool,
) -> PResult<Either<Vec<((Q, Q), usize, Basis)>, Vec<((Q, Q), usize)>>> {
    let (eps, inf, sup) = (eps.as_ref(), inf.as_ref(), sup.as_ref());
    if basis {
        let roots =
            ri::dup_isolate_real_roots_list_basis(&[f.to_vec()], k, eps, inf, sup, false, fast)?;
        return Ok(Either::A(
            roots
                .into_iter()
                .map(|r| {
                    (
                        q2(r.interval),
                        r.indices.get(&0).copied().unwrap_or(0),
                        r.basis.to_vec(),
                    )
                })
                .collect(),
        ));
    }
    let roots = ri::dup_isolate_real_roots(f, k, eps, inf, sup, fast)?;
    Ok(Either::B(
        roots.into_iter().map(|(i, m)| (q2(i), m)).collect(),
    ))
}

#[allow(clippy::too_many_arguments)]
fn isolate_real_list(
    polys: &[Vec<Coef>],
    k: &Dom,
    eps: Option<BigRational>,
    inf: Option<BigRational>,
    sup: Option<BigRational>,
    strict: bool,
    basis: bool,
    fast: bool,
) -> PResult<Either<Vec<((Q, Q), Indices, Basis)>, Vec<((Q, Q), Indices)>>> {
    let (eps, inf, sup) = (eps.as_ref(), inf.as_ref(), sup.as_ref());
    if basis {
        let roots = ri::dup_isolate_real_roots_list_basis(polys, k, eps, inf, sup, strict, fast)?;
        return Ok(Either::A(
            roots
                .into_iter()
                .map(|r| (q2(r.interval), Indices(r.indices), r.basis.to_vec()))
                .collect(),
        ));
    }
    let roots = ri::dup_isolate_real_roots_list(polys, k, eps, inf, sup, strict, fast)?;
    Ok(Either::B(
        roots
            .into_iter()
            .map(|(i, m)| (q2(i), Indices(m)))
            .collect(),
    ))
}

dfn!(DUP_STURM, "rootisolation", ctx, dup_sturm(f: dup[K], K: dom) => ri::dup_sturm(&f, &K));
dfn!(DUP_ROOT_UPPER_BOUND, "rootisolation", ctx, dup_root_upper_bound(f: dup[K], K: dom) => ri::dup_root_upper_bound(&f, &K).map(|b| b.map(Q)));
dfn!(DUP_ROOT_LOWER_BOUND, "rootisolation", ctx, dup_root_lower_bound(f: dup[K], K: dom) => ri::dup_root_lower_bound(&f, &K).map(|b| b.map(Q)));
dfn!(DUP_CAUCHY_UPPER_BOUND, "rootisolation", ctx, dup_cauchy_upper_bound(f: dup[K], K: dom) => ri::dup_cauchy_upper_bound(&f, &K).map(Q));
dfn!(DUP_CAUCHY_LOWER_BOUND, "rootisolation", ctx, dup_cauchy_lower_bound(f: dup[K], K: dom) => ri::dup_cauchy_lower_bound(&f, &K).map(Q));
dfn!(DUP_MIGNOTTE_SEP_BOUND_SQUARED, "rootisolation", ctx, dup_mignotte_sep_bound_squared(f: dup[K], K: dom) => ri::dup_mignotte_sep_bound_squared(&f, &K).map(Q));
dfn!(DUP_REFINE_REAL_ROOT, "rootisolation", ctx, dup_refine_real_root(f: dup[K], s: obj, t: obj, K: dom, eps: opt = None, steps: opt = None, disjoint: opt = None, fast: bool = false) => {
    let steps = match steps.filter(|s| !s.is_none()) { Some(s) => Some(super::usize_arg(ctx, &s, "steps")?), None => None };
    ri::dup_refine_real_root(&f, &rat1(ctx, &s)?, &rat1(ctx, &t)?, &K, rat(ctx, &eps)?.as_ref(), steps, rat(ctx, &disjoint)?.as_ref(), fast).map(q2)
});
dfn!(DUP_ISOLATE_REAL_ROOTS_SQF, "rootisolation", ctx, dup_isolate_real_roots_sqf(f: dup[K], K: dom, eps: opt = None, inf: opt = None, sup: opt = None, fast: bool = false, blackbox: bool = false) =>
    reals_sqf(&f, &K, &rat(ctx, &eps)?, &rat(ctx, &inf)?, &rat(ctx, &sup)?, fast, blackbox));
dfn!(DUP_ISOLATE_REAL_ROOTS, "rootisolation", ctx, dup_isolate_real_roots(f: dup[K], K: dom, eps: opt = None, inf: opt = None, sup: opt = None, basis: bool = false, fast: bool = false) =>
    isolate_real(&f, &K, rat(ctx, &eps)?, rat(ctx, &inf)?, rat(ctx, &sup)?, basis, fast));
dfn!(DUP_ISOLATE_REAL_ROOTS_LIST, "rootisolation", ctx, dup_isolate_real_roots_list(polys: dups[K], K: dom, eps: opt = None, inf: opt = None, sup: opt = None, strict: bool = false, basis: bool = false, fast: bool = false) =>
    isolate_real_list(&polys, &K, rat(ctx, &eps)?, rat(ctx, &inf)?, rat(ctx, &sup)?, strict, basis, fast));
dfn!(DUP_COUNT_REAL_ROOTS, "rootisolation", ctx, dup_count_real_roots(f: dup[K], K: dom, inf: opt = None, sup: opt = None) =>
    ri::dup_count_real_roots(&f, &K, rat(ctx, &inf)?.as_ref(), rat(ctx, &sup)?.as_ref()));
dfn!(DUP_COUNT_COMPLEX_ROOTS, "rootisolation", ctx, dup_count_complex_roots(f: dup[K], K: dom, inf: opt = None, sup: opt = None, exclude: opt = None) => {
    let ex = exclude_arg(ctx, exclude)?;
    let names: Vec<&str> = ex.iter().flatten().map(String::as_str).collect();
    let ex = match &ex {
        None => Exclude::Nothing,
        Some(v) if v.len() == 1 && v[0] == "__bisection__" => Exclude::Bisection,
        Some(_) => Exclude::Sides(&names),
    };
    ri::dup_count_complex_roots(&f, &K, point(ctx, &inf)?.as_ref(), point(ctx, &sup)?.as_ref(), ex)
});
dfn!(DUP_ISOLATE_COMPLEX_ROOTS_SQF, "rootisolation", ctx, dup_isolate_complex_roots_sqf(f: dup[K], K: dom, eps: opt = None, inf: opt = None, sup: opt = None, blackbox: bool = false) =>
    complexes_sqf(&f, &K, &rat(ctx, &eps)?, &rat(ctx, &inf)?, &rat(ctx, &sup)?, blackbox));
dfn!(DUP_ISOLATE_ALL_ROOTS_SQF, "rootisolation", ctx, dup_isolate_all_roots_sqf(f: dup[K], K: dom, eps: opt = None, inf: opt = None, sup: opt = None, fast: bool = false, blackbox: bool = false) => {
    let (eps, inf, sup) = (rat(ctx, &eps)?, rat(ctx, &inf)?, rat(ctx, &sup)?);
    if blackbox {
        ri::dup_isolate_all_roots_sqf_blackbox(&f, &K, eps.as_ref(), inf.as_ref(), sup.as_ref(), fast).map(|(r, c)| {
            (Reals::Boxes(r.into_iter().map(Boxed).collect()), Complexes::Boxes(c.into_iter().map(Boxed).collect()))
        })
    } else {
        ri::dup_isolate_all_roots_sqf(&f, &K, eps.as_ref(), inf.as_ref(), sup.as_ref(), fast).map(|(r, c)| {
            (Reals::Plain(r.into_iter().map(q2).collect()), Complexes::Plain(c.into_iter().map(rect).collect()))
        })
    }
});
dfn!(DUP_ISOLATE_ALL_ROOTS, "rootisolation", ctx, dup_isolate_all_roots(f: dup[K], K: dom, eps: opt = None, inf: opt = None, sup: opt = None, fast: bool = false) =>
ri::dup_isolate_all_roots(&f, &K, rat(ctx, &eps)?.as_ref(), rat(ctx, &inf)?.as_ref(), rat(ctx, &sup)?.as_ref(), fast).map(|(r, c)| {
    (
        r.into_iter().map(|(i, k)| (q2(i), k)).collect::<Vec<_>>(),
        c.into_iter().map(|(i, k)| (rect(i), k)).collect::<Vec<_>>(),
    )
}));
