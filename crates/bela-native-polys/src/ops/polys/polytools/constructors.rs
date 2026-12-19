//! `minimal_polynomial`/`minpoly`, `construct_domain`, `itermonomials` and
//! `poly`.
#[allow(unused_imports)]
use crate::ValueExt as _;
#[allow(unused_imports)]
use crate::{CtxPolysExt as _, HostPolysExt as _, ValueExt as _};
use bela_polytools::prelude::DomainsContext as _;
use bela_polytools::prelude::MinpolyContext as _;
use bela_polytools::prelude::OptionsConstructContext as _;
#[allow(unused_imports)]
use bela_polytools::prelude::*;

use bela_core::{Error, Expr, Special};
use bela_polys::domain::Dom;

use crate::bind::Args;
use crate::context::Ctx;
use crate::error::{NativeError, Result};
use crate::op::{Lit, Op, Param, Ty, opt, pos, varargs, varkw};
use crate::value::Value;

use super::options::{Options, allowed_flags};

const MINPOLY_PARAMS: &[Param] = &[
    pos("ex", Ty::Expr),
    opt("x", Ty::Any, Lit::None),
    opt("compose", Ty::Truthy, Lit::Bool(true)),
    opt("polys", Ty::Truthy, Lit::Bool(false)),
    opt("domain", Ty::Any, Lit::None),
];

pub static MINIMAL_POLYNOMIAL: Op = Op::function(
    "minimal_polynomial",
    "sympy.polys.numberfields.minpoly.minimal_polynomial",
    MINPOLY_PARAMS,
    Ty::Any,
    minimal_polynomial,
);

pub static MINPOLY: Op = Op::function(
    "minpoly",
    "sympy.polys.numberfields.minpoly.minpoly",
    MINPOLY_PARAMS,
    Ty::Any,
    minimal_polynomial,
);

pub static CONSTRUCT_DOMAIN: Op = Op::function(
    "construct_domain",
    "sympy.polys.constructor.construct_domain",
    &[pos("obj", Ty::Any), varkw("args")],
    Ty::Any,
    construct_domain,
);

pub static ITERMONOMIALS: Op = Op::function(
    "itermonomials",
    "sympy.polys.monomials.itermonomials",
    &[
        pos("variables", Ty::Any),
        pos("max_degrees", Ty::Any),
        opt("min_degrees", Ty::Any, Lit::None),
    ],
    Ty::Any,
    itermonomials,
);

pub static POLY: Op = Op::function(
    "poly",
    "sympy.polys.polytools.poly",
    &[
        pos("expr", Ty::Any),
        varargs("gens", Ty::Any),
        varkw("args"),
    ],
    Ty::Any,
    poly,
);

fn not_implemented(m: String) -> NativeError {
    NativeError::Core(Error::NotImplemented(m))
}

/// `_minpoly_symbols(domain)`: the symbols of a `minimal_polynomial` ground
/// domain: none for `QQ`, the generators of a fraction field `QQ(y, ...)`.
fn minpoly_symbols(ctx: &Ctx<'_>, domain: &Value) -> Result<Vec<Expr>> {
    let text = match ctx.domain(domain)? {
        Some(d) => d.name(),
        None => match ctx.string_value(domain) {
            Some(s) => s,
            None => {
                return Err(not_implemented(format!(
                    "minimal_polynomial over {}",
                    ctx.host.repr(domain)?
                )));
            }
        },
    };
    let d = bela_polytools::options::domain_from_name(ctx.core, &text).ok();
    match d {
        Some(Dom::QQ) => Ok(vec![]),
        Some(Dom::Frac(r) | Dom::Poly(r)) if matches!(r.dom, Dom::ZZ | Dom::QQ) => {
            Ok(r.symbols.iter().map(|g| ctx.core.gen_expr(g)).collect())
        }
        _ => Err(not_implemented(format!("minimal_polynomial over {text}"))),
    }
}

/// `minimal_polynomial(ex, x=None, compose=True, polys=False, domain=None)`.
fn minimal_polynomial(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let mut ex = a.expr(ctx, 0)?;
    let domain = a.value(4);
    if let Some(s) = ctx.string_value(&domain) {
        let special = [
            Special::ImaginaryUnit,
            Special::GoldenRatio,
            Special::TribonacciConstant,
        ]
        .iter()
        .any(|c| ex == ctx.core.special(*c));
        let rational = matches!(
            ex.as_number(),
            Some(bela_core::Number::Integer(_) | bela_core::Number::Rational(_))
        );
        if !s.is_empty() && !(rational || special) {
            // SymPy uses a string domain only to factor; elsewhere it fails.
            return Err(NativeError::Core(Error::Attribute(
                "'str' object has no attribute 'is_QQ'".into(),
            )));
        }
    }
    let xv = a.value(1);
    let xs = if xv.is_none() {
        None
    } else {
        Some(ctx.sympify_expr(&xv)?)
    };
    // `AlgebraicNumber`s stand for their values (a host class).
    match ctx.host.call_function(
        "sympy_bela.polys",
        "_algebraic_numbers_as_values",
        vec![Value::Expr(ex.clone())],
        vec![],
    ) {
        Ok(v) => ex = ctx.basic(&v)?,
        Err(NativeError::Core(Error::Unsupported(_))) => {}
        Err(e) => return Err(e),
    }
    let compose = a.truthy(ctx, 2)?;
    let polys = a.truthy(ctx, 3)?;
    let core = ctx.core;
    let (result, x) = match ctx.domain(&domain)? {
        Some(Dom::Alg(k)) => {
            ctx.detached(|| core.minimal_polynomial_in_field(&ex, xs.as_ref(), &k))?
        }
        _ => {
            let symbols = if ctx.truthy(&domain)? {
                Some(minpoly_symbols(ctx, &domain)?)
            } else {
                None
            };
            let dom = symbols.map(|symbols| bela_polytools::minpoly::MinpolyDomain { symbols });
            ctx.detached(|| core.minimal_polynomial(&ex, xs.as_ref(), compose, dom))?
        }
    };
    if !polys {
        return Ok(Value::Expr(result));
    }
    // `PurePoly(result, x, field=True)` without `x`, else `Poly(...)`.
    let mut opt = Options::build(
        ctx,
        &[Value::Expr(x)],
        &[("field".to_string(), Value::Bool(true))],
    )?;
    match super::polify::poly_from_expr(ctx, &Value::Expr(result), &mut opt)? {
        Ok((p, _)) => Ok(Value::poly(p, xs.is_none())),
        Err(f) => Err(super::polify::computation_failed(ctx, "Poly", 1, &f)),
    }
}

/// `construct_domain(obj, **args)`: `(K, coeffs)`, with `coeffs` of the
/// shape of `obj` (a list, a dict of the same keys, or one element).
fn construct_domain(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let opts = Options::build(ctx, &[], &a.varkw)?.poly_opts();
    let obj = a.value(0);
    enum Shape {
        Dict(Vec<Value>),
        List,
        One,
    }
    let (shape, items) = match &obj {
        Value::Dict(kv) => (
            Shape::Dict(kv.iter().map(|(k, _)| k.clone()).collect()),
            kv.iter().map(|(_, v)| v.clone()).collect(),
        ),
        Value::List(xs) | Value::Tuple(xs) | Value::Set(xs) => (Shape::List, xs.clone()),
        Value::Expr(_) | Value::Int(_) | Value::Float(_) | Value::Bool(_) | Value::None => {
            (Shape::One, vec![obj.clone()])
        }
        v => match ctx.items(v)? {
            Some(crate::context::Items::Mapping(kv)) => (
                Shape::Dict(kv.iter().map(|(k, _)| k.clone()).collect()),
                kv.into_iter().map(|(_, v)| v).collect(),
            ),
            Some(crate::context::Items::Set(xs) | crate::context::Items::Sequence(xs)) => {
                (Shape::List, xs)
            }
            None => (Shape::One, vec![obj.clone()]),
        },
    };
    let coeffs = items
        .iter()
        .map(|v| ctx.sympify_expr(v))
        .collect::<Result<Vec<_>>>()?;
    let core = ctx.core;
    let (dom, cs) = ctx.detached(|| core.construct_domain_opts(&coeffs, &opts))?;
    let els: Vec<Value> = cs.into_iter().map(|c| Value::element(&dom, c)).collect();
    let out = match shape {
        Shape::Dict(keys) => Value::Dict(keys.into_iter().zip(els).collect()),
        Shape::List => Value::List(els),
        Shape::One => els.into_iter().next().expect("one coefficient"),
    };
    Ok(Value::Tuple(vec![Value::Domain(dom), out]))
}

fn value_error(m: &str) -> NativeError {
    NativeError::Core(Error::InvalidArgument(m.into()))
}

fn ints(ctx: &Ctx<'_>, v: &Value) -> Result<Option<Vec<i64>>> {
    match v {
        Value::List(xs) | Value::Tuple(xs) => Ok(Some(
            xs.iter()
                .map(|x| {
                    ctx.host
                        .int(x)?
                        .to_i64()
                        .ok_or_else(|| value_error("degree too large"))
                })
                .collect::<Result<_>>()?,
        )),
        _ => Ok(None),
    }
}

fn int(ctx: &Ctx<'_>, v: &Value) -> Result<i64> {
    ctx.host
        .int(v)?
        .to_i64()
        .ok_or_else(|| value_error("degree too large"))
}

/// The index tuples of `combinations_with_replacement(range(n), k)`.
fn combinations(n: usize, k: usize) -> Vec<Vec<usize>> {
    let mut out = vec![];
    if n == 0 {
        if k == 0 {
            out.push(vec![]);
        }
        return out;
    }
    let mut idx = vec![0usize; k];
    loop {
        out.push(idx.clone());
        let Some(i) = (0..k).rev().find(|&i| idx[i] != n - 1) else {
            return out;
        };
        let v = idx[i] + 1;
        for j in idx.iter_mut().skip(i) {
            *j = v;
        }
    }
}

/// The index tuples of `product(range(n), repeat=k)`.
fn products(n: usize, k: usize) -> Vec<Vec<usize>> {
    let mut out: Vec<Vec<usize>> = vec![vec![]];
    for _ in 0..k {
        out = out
            .into_iter()
            .flat_map(|p| {
                (0..n).map(move |i| {
                    let mut q = p.clone();
                    q.push(i);
                    q
                })
            })
            .collect();
    }
    out
}

fn iter_of(items: Vec<Value>) -> Value {
    let mut it = items.into_iter();
    Value::iter(move || Ok(it.next()))
}

/// `itermonomials(variables, max_degrees, min_degrees=None)`: a generator
/// of the monomials (SymPy's checks run at the first item, as a generator
/// function's body does).
fn itermonomials(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    match monomials(ctx, a) {
        Ok(v) => Ok(v),
        Err(e) => {
            let mut e = Some(e);
            Ok(Value::iter(move || match e.take() {
                Some(e) => Err(e),
                None => Ok(None),
            }))
        }
    }
}

fn monomials(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let vars_v = a.value(0);
    let vars: Vec<Expr> = match &vars_v {
        Value::List(xs) | Value::Tuple(xs) => xs.clone(),
        v => ctx.host.iter_items(v, false)?.ok_or_else(|| {
            NativeError::Core(Error::Type(format!(
                "'{}' object is not iterable",
                ctx.host.type_name(v)
            )))
        })?,
    }
    .iter()
    .map(|v| ctx.sympify_expr(v))
    .collect::<Result<_>>()?;
    let mins_v = a.value(2);
    let core = ctx.core;
    if let Some(maxs) = ints(ctx, &a.value(1))? {
        let n = vars.len();
        if maxs.len() != n {
            return Err(value_error("Argument sizes do not match"));
        }
        let mins = if mins_v.is_none() {
            vec![0; n]
        } else {
            let Some(m) = ints(ctx, &mins_v)? else {
                return Err(value_error("min_degrees is not a list"));
            };
            if m.len() != n {
                return Err(value_error("Argument sizes do not match"));
            }
            if m.iter().any(|&i| i < 0) {
                return Err(value_error("min_degrees cannot contain negative numbers"));
            }
            m
        };
        if (0..n).any(|i| mins[i] > maxs[i]) {
            return Err(value_error(
                "min_degrees[i] must be <= max_degrees[i] for all i",
            ));
        }
        let mut combos: Vec<Vec<Expr>> = vec![vec![]];
        for (i, v) in vars.iter().enumerate() {
            let ps = (mins[i]..=maxs[i])
                .map(|e| core.pow(v, &core.integer(bela_core::Integer::from(e))))
                .collect::<bela_core::Result<Vec<_>>>()?;
            combos = combos
                .into_iter()
                .flat_map(|c| {
                    ps.iter().map(move |p| {
                        let mut d = c.clone();
                        d.push(p.clone());
                        d
                    })
                })
                .collect();
        }
        let items = combos
            .into_iter()
            .map(|c| Ok(Value::Expr(core.mul(c)?)))
            .collect::<Result<Vec<_>>>()?;
        return Ok(iter_of(items));
    }
    let max_degree = int(ctx, &a.value(1))?;
    if max_degree < 0 {
        return Err(value_error("max_degrees cannot be negative"));
    }
    let min_degree = if mins_v.is_none() {
        0
    } else {
        let m = int(ctx, &mins_v)?;
        if m < 0 {
            return Err(value_error("min_degrees cannot be negative"));
        }
        m
    };
    if min_degree > max_degree {
        return Ok(iter_of(vec![]));
    }
    let one = core.integer(bela_core::Integer::from(1));
    if vars.is_empty() || max_degree == 0 {
        return Ok(iter_of(vec![Value::Expr(one)]));
    }
    let mut all = vars.clone();
    all.push(one);
    let commutative = all.iter().all(bela_core::assume::commutes);
    let k = max_degree as usize;
    let combos = if commutative {
        combinations(all.len(), k)
    } else {
        products(all.len(), k)
    };
    let d = (max_degree - min_degree) as usize;
    let one_idx = all.len() - 1;
    let mut seen: Vec<Expr> = vec![];
    let mut set = std::collections::HashSet::new();
    for c in combos {
        if c.iter().filter(|&&i| i == one_idx).count() > d {
            continue;
        }
        let m = core.mul(c.iter().map(|&i| all[i].clone()).collect::<Vec<_>>())?;
        if set.insert(m.clone()) {
            seen.push(m);
        }
    }
    Ok(iter_of(seen.into_iter().map(Value::Expr).collect()))
}

/// `poly(expr, *gens, **args)`: a `Poly` built without expanding first.
fn poly(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let v = a.value(0);
    if let Some((p, _)) = ctx.poly_of(&v)? {
        // `Poly(expr, *gens, **args)` of a poly.
        let opt = Options::build(ctx, &a.varargs, &a.varkw)?;
        return Ok(Value::poly(super::polify::from_poly(ctx, &p, &opt)?, false));
    }
    allowed_flags(&a.varkw, &[])?;
    let mut opts = Options::build(ctx, &a.varargs, &a.varkw)?.poly_opts();
    if !a.varkw.iter().any(|(n, _)| n == "expand") {
        opts.expand = false;
    }
    let e = ctx.sympify_expr(&v)?;
    let core = ctx.core;
    let p = ctx.detached(|| core.poly_efficient(&e, &opts))?;
    Ok(Value::poly(p, false))
}
