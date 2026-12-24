//! `reduced` and `is_zero_dimensional` of `sympy.polys.polytools`, over
//! the engine's Groebner bases (`bela_polytools::groebner`).
#[allow(unused_imports)]
use crate::ValueExt as _;
#[allow(unused_imports)]
use crate::{CtxPolysExt as _, HostPolysExt as _, ValueExt as _};
use bela_polytools::prelude::GroebnerContext as _;
use bela_polytools::prelude::OptionsConstructContext as _;
use bela_polytools::prelude::PolyApiDomainConversionContext as _;
use bela_polytools::prelude::PolyApiRepresentationContext as _;
#[allow(unused_imports)]
use bela_polytools::prelude::*;

use std::sync::Arc;

use bela_core::Compound;
use bela_core::Expr;
use bela_core::Node;
use bela_polys::orderings::MonomialOrder;
use bela_polytools::groebner::groebner_method;
use bela_polytools::poly::Poly;

use super::gcd::iterable;
use super::options::{Options, Order, allowed_flags, monomial_key};
use super::polify::{computation_failed, out, parallel_poly_from_expr};
use crate::bind::Args;
use crate::context::Ctx;
use crate::error::{NativeError, Result};
use crate::op::{Lit, Op, Ty, opt, pos, varargs, varkw};
use crate::value::{GroebnerValue, Value};

pub static REDUCED: Op = Op::function(
    "reduced",
    "sympy.polys.polytools.reduced",
    &[
        pos("f", Ty::Expr),
        pos("G", Ty::Expr),
        varargs("gens", Ty::Expr),
        varkw("args"),
    ],
    Ty::Any,
    reduced,
);
pub static IS_ZERO_DIMENSIONAL: Op = Op::function(
    "is_zero_dimensional",
    "sympy.polys.polytools.is_zero_dimensional",
    &[pos("F", Ty::Expr), varargs("gens", Ty::Expr), varkw("args")],
    Ty::Any,
    is_zero_dimensional,
);

/// An equation as `lhs - rhs`, as `parallel_poly_from_expr` takes it.
fn equation(ctx: &Ctx<'_>, v: Value) -> Result<Value> {
    if let Value::Expr(e) = &v
        && let Node::Compound(Compound::Equality, a) = e.node()
    {
        return Ok(Value::Expr(ctx.core.sub(&a[0], &a[1])?));
    }
    Ok(v)
}

fn builtin_order(ctx: &Ctx<'_>, opt: &Options) -> Result<MonomialOrder> {
    resolve_order(ctx, opt.order())
}

/// A monomial order: a host's order object of a builtin order (`grlex`,
/// whose `str` is its alias) is that order.
fn resolve_order(ctx: &Ctx<'_>, o: Order) -> Result<MonomialOrder> {
    match o {
        Order::Builtin(o) => Ok(o),
        Order::Host(v) => ctx
            .host
            .to_str(&v)
            .ok()
            .and_then(|n| MonomialOrder::from_name(&n))
            .ok_or_else(|| {
                NativeError::Core(bela_core::Error::Unsupported(
                    "a monomial order given as a key function".into(),
                ))
            }),
    }
}

/// The items of `F` (a sequence) as `parallel_poly_from_expr` takes them.
fn items(ctx: &Ctx<'_>, v: &Value) -> Result<Vec<Value>> {
    let Some(xs) = iterable(ctx, v)? else {
        return Err(NativeError::Core(bela_core::Error::Type(format!(
            "'{}' object is not iterable",
            ctx.host.type_name(v)
        ))));
    };
    xs.into_iter().map(|x| equation(ctx, x)).collect()
}

/// `parallel_poly_from_expr(exprs, *gens, **args)`, `ComputationFailed`
/// as SymPy names it.
fn polys_of(
    ctx: &Ctx<'_>,
    name: &str,
    nargs: usize,
    exprs: &[Value],
    a: &Args,
    flags: &[&str],
) -> Result<(Vec<(Poly, bool)>, Options)> {
    allowed_flags(&a.varkw, flags)?;
    let mut opt = Options::build(ctx, &a.varargs, &a.varkw)?;
    match parallel_poly_from_expr(ctx, exprs, &mut opt)? {
        Ok(ps) => Ok((ps, opt)),
        Err(f) => Err(computation_failed(ctx, name, nargs, &f)),
    }
}

fn reduced(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let mut exprs = vec![equation(ctx, a.value(0))?];
    exprs.extend(items(ctx, &a.value(1))?);
    let (ps, opt) = polys_of(ctx, "reduced", 0, &exprs, a, &["polys", "auto"])?;
    let order = builtin_order(ctx, &opt)?;
    let polys: Vec<Poly> = ps.into_iter().map(|(p, _)| p).collect();
    let core = ctx.core;
    let auto = opt.auto();
    let (q, r) = ctx
        .detached(|| core.groebner_divide(&polys[0], &polys[1..], order, auto))
        .map_err(bela_core::Error::from)?;
    let p = opt.polys() == Some(true);
    let q = q.into_iter().map(|x| out(ctx, x, false, p)).collect();
    Ok(Value::Tuple(vec![Value::List(q), out(ctx, r, false, p)]))
}

fn is_zero_dimensional(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let exprs = items(ctx, &a.value(0))?;
    let (polys, opt) = if exprs.is_empty() {
        allowed_flags(&a.varkw, &["polys", "method"])?;
        (vec![], Options::build(ctx, &a.varargs, &a.varkw)?)
    } else {
        polys_of(
            ctx,
            "groebner",
            exprs.len(),
            &exprs,
            a,
            &["polys", "method"],
        )?
    };
    let order = builtin_order(ctx, &opt)?;
    let method = groebner_method(opt.method().as_deref()).map_err(bela_core::Error::from)?;
    let polys: Vec<Poly> = polys.into_iter().map(|(p, _)| p).collect();
    let gens: Vec<Expr> = if polys.is_empty() {
        a.varargs_exprs(ctx)?
    } else {
        vec![]
    };
    let core = ctx.core;
    let g = ctx
        .detached(|| core.groebner_basis_of(&polys, gens, order, method))
        .map_err(bela_core::Error::from)?;
    Ok(Value::Bool(g.is_zero_dimensional()))
}

pub static GROEBNER: Op = Op::function(
    "groebner",
    "sympy.polys.polytools.groebner",
    &[pos("F", Ty::Any), varargs("gens", Ty::Expr), varkw("args")],
    Ty::Any,
    groebner,
);
pub static GROEBNER_FGLM: Op = Op::method(
    "GroebnerBasis.fglm",
    "sympy.polys.polytools.GroebnerBasis.fglm",
    "GroebnerBasis",
    &[pos("self", Ty::Any), pos("order", Ty::Any)],
    Ty::Any,
    fglm,
);
pub static GROEBNER_REDUCE: Op = Op::method(
    "GroebnerBasis.reduce",
    "sympy.polys.polytools.GroebnerBasis.reduce",
    "GroebnerBasis",
    &[
        pos("self", Ty::Any),
        pos("expr", Ty::Any),
        opt("auto", Ty::Truthy, Lit::Bool(true)),
    ],
    Ty::Any,
    reduce,
);
pub static GROEBNER_CONTAINS: Op = Op::method(
    "GroebnerBasis.contains",
    "sympy.polys.polytools.GroebnerBasis.contains",
    "GroebnerBasis",
    &[pos("self", Ty::Any), pos("poly", Ty::Any)],
    Ty::Any,
    contains,
);

/// `groebner(F, *gens, **args)` (`GroebnerBasis(F, *gens, **args)`): the
/// reduced basis of the polys `parallel_poly_from_expr` makes of `F`.
fn groebner(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let exprs = items(ctx, &a.value(0))?;
    let (polys, opt) = if exprs.is_empty() {
        allowed_flags(&a.varkw, &["polys", "method"])?;
        (vec![], Options::build(ctx, &a.varargs, &a.varkw)?)
    } else {
        polys_of(
            ctx,
            "groebner",
            exprs.len(),
            &exprs,
            a,
            &["polys", "method"],
        )?
    };
    let order = builtin_order(ctx, &opt)?;
    let method = groebner_method(opt.method().as_deref()).map_err(bela_core::Error::from)?;
    let polys: Vec<Poly> = polys.into_iter().map(|(p, _)| p).collect();
    let gens: Vec<Expr> = if polys.is_empty() {
        a.varargs_exprs(ctx)?
    } else {
        vec![]
    };
    let core = ctx.core;
    let g = ctx
        .detached(|| core.groebner_basis_of(&polys, gens, order, method))
        .map_err(bela_core::Error::from)?;
    Ok(Value::Groebner(Arc::new(GroebnerValue {
        g,
        polys: opt.polys().unwrap_or(false),
    })))
}

/// The receiver basis.
fn this(ctx: &Ctx<'_>, a: &Args) -> Result<Arc<GroebnerValue>> {
    let v = a.value(0);
    ctx.groebner_basis(&v)?.ok_or_else(|| {
        NativeError::Core(bela_core::Error::Type(format!(
            "expected a GroebnerBasis, got {}",
            ctx.host.type_name(&v)
        )))
    })
}

/// `G.fglm(order)`: the basis for another monomial order (the basis
/// itself for its own order).
fn fglm(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let g = this(ctx, a)?;
    let to = resolve_order(ctx, monomial_key(ctx, &a.value(1))?)?;
    let core = ctx.core;
    match ctx
        .detached(|| g.g.fglm(core, to))
        .map_err(bela_core::Error::from)?
    {
        None => Ok(a.value(0)),
        Some(h) => Ok(Value::Groebner(Arc::new(GroebnerValue {
            g: h,
            polys: g.polys,
        }))),
    }
}

/// `Q, r` of `G.reduce(expr, auto)`.
fn reduce_of(ctx: &Ctx<'_>, g: &GroebnerValue, v: &Value, auto: bool) -> Result<(Vec<Poly>, Poly)> {
    // The division is over the field with `auto`: so may the dividend be.
    let dom = if auto && !g.g.dom.is_field() && g.g.dom.has_assoc_field() {
        g.g.dom.get_field()
    } else {
        g.g.dom.clone()
    };
    let f = if let Some((p, _)) = ctx.poly_of(v)? {
        if p.gens != g.g.gens {
            return Err(NativeError::Core(bela_core::Error::InvalidArgument(
                "the polynomial's generators differ from the basis's".into(),
            )));
        }
        ctx.core.poly_set_domain(&p, &dom)?
    } else {
        // `Poly(expr, *gens, domain=K)`.
        let gens: Vec<Value> = g.g.gens.iter().cloned().map(Value::Expr).collect();
        let kw = vec![("domain".to_string(), Value::Domain(dom))];
        let opt = Options::build(ctx, &gens, &kw)?;
        let e = ctx.sympify_expr(v)?;
        ctx.core.poly_new_opts(&e, &opt.poly_opts())?
    };
    let core = ctx.core;
    Ok(ctx
        .detached(|| g.g.reduce(core, &f, auto))
        .map_err(bela_core::Error::from)?)
}

fn reduce(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let g = this(ctx, a)?;
    let auto = a.truthy(ctx, 2)?;
    let (q, r) = reduce_of(ctx, &g, &a.value(1), auto)?;
    let q = q.into_iter().map(|x| out(ctx, x, false, g.polys)).collect();
    Ok(Value::Tuple(vec![
        Value::List(q),
        out(ctx, r, false, g.polys),
    ]))
}

/// `G.contains(poly)`: whether the remainder of `poly` is zero.
fn contains(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let g = this(ctx, a)?;
    let (_, r) = reduce_of(ctx, &g, &a.value(1), true)?;
    Ok(Value::Bool(ctx.core.poly_is_zero(&r)))
}

pub use bela_native_poly_values::models::groebner_format::{groebner_str, printed_node};
