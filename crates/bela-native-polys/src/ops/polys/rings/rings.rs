//! `sympy.polys.rings.ring`/`xring`/`vring` and `sympy.polys.fields.field`/
//! `xfield`/`vfield`: a sparse polynomial ring (or rational function
//! field) object ([`Value::Ring`]) and its generators (domain elements).
#[allow(unused_imports)]
use crate::ValueExt as _;
#[allow(unused_imports)]
use crate::{CtxPolysExt as _, HostPolysExt as _, ValueExt as _};
use bela_polytools::prelude::DomainsContext as _;
#[allow(unused_imports)]
use bela_polytools::prelude::*;

use std::sync::Arc;

use bela_core::{Error, Expr};
use bela_polys::domain::{Coef, Dom};
use bela_polys::fields::SFrac;
use bela_polys::orderings::MonomialOrder;
use bela_polys::rings::{PolyRing, SPoly};

use crate::bind::{Args, bind};
use crate::context::Ctx;
use crate::error::{NativeError, Result};
use crate::op::{Kernel, Lit, Op, Param, Ty, opt, pos};
use crate::value::Value;

const PARAMS: &[Param] = &[
    pos("symbols", Ty::Any),
    pos("domain", Ty::Any),
    opt("order", Ty::Any, Lit::Name("lex")),
];

const fn function(name: &'static str, sympy: &'static str, k: Kernel) -> Op {
    Op::function(name, sympy, PARAMS, Ty::Any, k)
}

pub static RING: Op = function("ring", "sympy.polys.rings.ring", ring);
pub static XRING: Op = function("xring", "sympy.polys.rings.xring", xring);
pub static VRING: Op = function("vring", "sympy.polys.rings.vring", vring);
pub static FIELD: Op = function("field", "sympy.polys.fields.field", field);
pub static XFIELD: Op = function("xfield", "sympy.polys.fields.xfield", xfield);
pub static VFIELD: Op = function("vfield", "sympy.polys.fields.vfield", vfield);

fn generators_error(msg: &str) -> NativeError {
    NativeError::Core(Error::Polynomial(format!("GeneratorsError: {msg}")))
}

/// `symbols(names, seq=seq)`.
fn named(ctx: &Ctx<'_>, names: Value, seq: bool) -> Result<Vec<Expr>> {
    let op = &crate::ops::symbols::SYMBOLS;
    let kw = if seq {
        vec![("seq".to_string(), Value::Bool(true))]
    } else {
        vec![]
    };
    let b = bind(op, vec![names], kw)?;
    match op.run(ctx, &b)? {
        Value::Tuple(xs) | Value::List(xs) => xs.iter().map(|x| ctx.basic(x)).collect(),
        v => Ok(vec![ctx.basic(&v)?]),
    }
}

/// `_parse_symbols(symbols)`: generators from a string of names, an
/// expression, or a sequence of names or of expressions.
fn parse_symbols(ctx: &Ctx<'_>, v: &Value) -> Result<Vec<Expr>> {
    if let Some(s) = ctx.string_value(v) {
        if s.is_empty() {
            return Ok(vec![]);
        }
        return named(ctx, Value::str(&s), true);
    }
    if let Value::Expr(e) = v {
        return Ok(vec![e.clone()]);
    }
    let items = match v {
        Value::List(xs) | Value::Tuple(xs) => Some(xs.clone()),
        _ => None,
    };
    if let Some(items) = items {
        if items.iter().all(|x| ctx.string_value(x).is_some()) {
            if items.is_empty() {
                return Ok(vec![]);
            }
            return named(ctx, Value::List(items), false);
        }
        if items.iter().all(|x| matches!(x, Value::Expr(_))) {
            return Ok(items
                .iter()
                .map(|x| x.as_expr().expect("an expression").clone())
                .collect());
        }
    }
    Err(generators_error(
        "expected a string, Symbol or expression or a non-empty sequence of strings, Symbols or expressions",
    ))
}

/// `PolyRing(symbols, domain, order)`.
pub fn new_ring(ctx: &Ctx<'_>, a: &Args) -> Result<Arc<PolyRing>> {
    let syms = parse_symbols(ctx, &a.value(0))?;
    let dom: Dom = super::options::domain_opt(ctx, &a.value(1))?;
    let order = match a.given(2) {
        Some(v) => super::domains::order_of(ctx, v)?,
        None => MonomialOrder::Lex,
    };
    from_parts(ctx, syms, dom, order)
}

/// The already-decoded constructor seam, shared with source-family owners.
/// No runtime options or expression conversion remains at this boundary.
pub fn from_parts(
    ctx: &Ctx<'_>,
    syms: Vec<Expr>,
    dom: Dom,
    order: MonomialOrder,
) -> Result<Arc<PolyRing>> {
    let gens: Vec<_> = syms.iter().map(|e| ctx.core.expr_gen(e)).collect();
    if let Dom::Poly(r) | Dom::Frac(r) = &dom {
        if gens.iter().any(|g| r.symbols.contains(g)) {
            return Err(generators_error(
                "polynomial ring and it's ground domain share generators",
            ));
        }
    }
    Ok(PolyRing::with_order(gens, dom, order))
}

fn gens(_r: &Arc<PolyRing>, field: bool, parent: &Value) -> Result<Vec<Value>> {
    let Value::Shared(parent) = parent else {
        unreachable!("published sparse parent")
    };
    if !field {
        let state = parent
            .typed::<super::parents::Parent>()
            .expect("polynomial parent");
        return super::parents::polynomial_peers(&state)?
            .generators
            .iter()
            .map(|storage| super::element_state::value(storage, parent))
            .collect();
    }
    let state = parent
        .typed::<super::parents::Parent>()
        .expect("fraction parent");
    super::parents::fraction_peers(&state)?
        .generators
        .iter()
        .map(|storage| super::element_state::value(storage, parent))
        .collect()
}

fn spread(ctx: &Ctx<'_>, a: &Args, field: bool) -> Result<Value> {
    let r = new_ring(ctx, a)?;
    let parent = super::parents::value_with_domain(ctx, r.clone(), field, a.value(1))?;
    let generators = gens(&r, field, &parent)?;
    let mut items = vec![parent];
    items.extend(generators);
    Ok(Value::Tuple(items))
}

fn grouped(ctx: &Ctx<'_>, a: &Args, field: bool) -> Result<Value> {
    let r = new_ring(ctx, a)?;
    let parent = super::parents::value_with_domain(ctx, r.clone(), field, a.value(1))?;
    let g = Value::Tuple(gens(&r, field, &parent)?);
    Ok(Value::Tuple(vec![parent, g]))
}

/// `vring`/`vfield`: the generators injected into the caller's globals
/// (`pollute`), the ring returned.
fn injected(ctx: &Ctx<'_>, a: &Args, field: bool) -> Result<Value> {
    let r = new_ring(ctx, a)?;
    let names = r
        .symbols
        .iter()
        .map(|g| Ok(bela_core::display::to_str_checked(&ctx.core.gen_expr(g))?))
        .collect::<Result<Vec<_>>>()?;
    let parent = super::parents::value_with_domain(ctx, r.clone(), field, a.value(1))?;
    ctx.host.pollute(&names, gens(&r, field, &parent)?)?;
    Ok(parent)
}

fn ring(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    spread(ctx, a, false)
}

fn xring(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    grouped(ctx, a, false)
}

fn vring(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    injected(ctx, a, false)
}

fn field(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    spread(ctx, a, true)
}

fn xfield(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    grouped(ctx, a, true)
}

fn vfield(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    injected(ctx, a, true)
}

/// Infer a common coefficient domain/generator order with the existing
/// polynomial bridge, then construct the already shared sparse values.
fn inferred(ctx: &Ctx<'_>, a: &Args, field: bool) -> Result<Value> {
    let v = a.value(0);
    let single = !ctx.host.is_sequence(&v)?;
    let values = if single {
        vec![v]
    } else {
        super::distributed::seq(ctx, &v)?
    };
    let mut exprs = Vec::new();
    for v in values {
        let e = ctx.sympify_expr(&v)?;
        if field {
            let (n, d) = ctx.core.numer_denom(&e)?;
            exprs.extend([n, d]);
        } else {
            exprs.push(e);
        }
    }
    let opts = super::options::Options::build(ctx, &a.varargs, &a.varkw)?;
    let order = match opts.order() {
        super::options::Order::Builtin(order) => order,
        super::options::Order::Host(order) => super::domains::order_of(ctx, &order)?,
    };
    let (gens, dom, polys) =
        bela_polytools::bridge::sring_parts_opts(ctx.core, &exprs, &opts.poly_opts())?;
    let ring = PolyRing::with_order(
        gens.iter().map(|g| ctx.core.expr_gen(g)).collect(),
        dom,
        order,
    );
    let domain = if field {
        Dom::Frac(ring.clone())
    } else {
        Dom::Poly(ring.clone())
    };
    let parent = super::parents::value(ring.clone(), field);
    let mut values = Vec::new();
    if field {
        for pair in polys.chunks_exact(2) {
            let numerator = SPoly::from_terms(&ring, pair[0].clone());
            let denominator = SPoly::from_terms(&ring, pair[1].clone());
            let fraction = SFrac::new(numerator, denominator).map_err(super::domains::perr)?;
            values.push(Value::element(&domain, Coef::Frac(Arc::new(fraction))));
        }
    } else {
        for terms in polys {
            values.push(Value::element(
                &domain,
                Coef::Poly(Arc::new(SPoly::from_terms(&ring, terms))),
            ));
        }
    }
    let results = if single {
        values
            .pop()
            .ok_or_else(|| Error::Runtime("missing inferred polynomial".into()))?
    } else {
        Value::List(values)
    };
    Ok(Value::Tuple(vec![parent, results]))
}
macro_rules! inferred_shape {
    ($id:ident, $name:literal, $module:literal, $field:expr) => {
        pub static $id: Op = Op::function(
            $name,
            concat!("sympy.polys.", $module, ".", $name),
            &[
                pos("exprs", Ty::Any),
                crate::op::varargs("symbols", Ty::Any),
                crate::op::varkw("options"),
            ],
            Ty::Any,
            |ctx, a| inferred(ctx, a, $field),
        );
    };
}
inferred_shape!(SRING, "sring", "rings", false);
inferred_shape!(SFIELD, "sfield", "fields", true);
