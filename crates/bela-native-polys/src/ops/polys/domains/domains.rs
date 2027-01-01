//! The polynomial domains' structural methods (`sympy.polys.domains`):
//! `poly_ring`, `frac_field`, `old_poly_ring`, `old_frac_field`,
//! `inject`, `drop`, `unify`, `get_ring`, `get_field`, `get_exact`, and
//! `Poly.get_domain`. A domain is a [`Value::Domain`] (an opaque handle);
//! a host domain object is read through [`Ctx::domain`].
#[allow(unused_imports)]
use crate::ValueExt as _;
#[allow(unused_imports)]
use crate::{CtxPolysExt as _, HostPolysExt as _, ValueExt as _};
use bela_polytools::prelude::DomainsContext as _;
use bela_polytools::prelude::NumberfieldsContext as _;
#[allow(unused_imports)]
use bela_polytools::prelude::*;

use bela_core::Error;
use bela_polys::agca::Order as OldOrder;
use bela_polys::domain::{Dom, PolyError};
use bela_polys::orderings::MonomialOrder;
use bela_polys::rings::{Gen, PolyRing};

use crate::bind::Args;
use crate::context::Ctx;
use crate::error::{NativeError, Result};
use crate::op::{Kernel, Lit, Op, Param, Ty, kwonly, opt, pos, varargs, varkw};
use crate::value::Value;

const fn method(
    class: &'static str,
    name: &'static str,
    sympy: &'static str,
    params: &'static [Param],
    k: Kernel,
) -> Op {
    Op::method(name, sympy, class, params, Ty::Any, k)
}

/// `Domain.<name>` statics.
macro_rules! domain_method {
    ($stat:ident, $name:literal, $params:expr, $kernel:ident) => {
        pub static $stat: Op = method(
            "Domain",
            concat!("Domain.", $name),
            concat!("sympy.polys.domains.domain.Domain.", $name),
            $params,
            $kernel,
        );
    };
}

const SELF: Param = pos("self", Ty::Any);
const SYMBOLS: &[Param] = &[SELF, varargs("symbols", Ty::Any)];
const ORDERED: &[Param] = &[
    SELF,
    varargs("symbols", Ty::Any),
    kwonly("order", Ty::Any, Lit::Name("lex")),
];
const KWARGS: &[Param] = &[SELF, varargs("symbols", Ty::Any), varkw("kwargs")];

domain_method!(POLY_RING, "poly_ring", ORDERED, poly_ring);
domain_method!(FRAC_FIELD, "frac_field", ORDERED, frac_field);
domain_method!(OLD_POLY_RING, "old_poly_ring", KWARGS, old_poly_ring);
domain_method!(OLD_FRAC_FIELD, "old_frac_field", KWARGS, old_frac_field);
domain_method!(INJECT, "inject", SYMBOLS, inject);
domain_method!(DROP, "drop", SYMBOLS, drop);
domain_method!(
    UNIFY,
    "unify",
    &[
        pos("K0", Ty::Any),
        pos("K1", Ty::Any),
        opt("symbols", Ty::Any, Lit::None)
    ],
    unify
);
domain_method!(GET_RING, "get_ring", &[SELF], get_ring);
domain_method!(GET_FIELD, "get_field", &[SELF], get_field);
domain_method!(GET_EXACT, "get_exact", &[SELF], get_exact);

pub static COMPOSITE_DROP: Op = Op::alias(
    &DROP,
    "CompositeDomain.drop",
    "sympy.polys.domains.compositedomain.CompositeDomain.drop",
    "CompositeDomain",
);
pub static COMPOSITE_INJECT: Op = Op::alias(
    &INJECT,
    "CompositeDomain.inject",
    "sympy.polys.domains.compositedomain.CompositeDomain.inject",
    "CompositeDomain",
);
pub static COMPOSITE_GET_EXACT: Op = Op::alias(
    &GET_EXACT,
    "CompositeDomain.get_exact",
    "sympy.polys.domains.compositedomain.CompositeDomain.get_exact",
    "CompositeDomain",
);

pub static POLY_GET_DOMAIN: Op = Op::method(
    "Poly.get_domain",
    "sympy.polys.polytools.Poly.get_domain",
    "Poly",
    &[pos("f", Ty::Any)],
    Ty::Any,
    poly_get_domain,
);

/// A domain operation's error as SymPy's exception (the binding's
/// `poly_error` mapping).
pub fn perr(e: PolyError) -> NativeError {
    NativeError::Core(match e {
        PolyError::ExactQuotientFailed => {
            Error::Polynomial("ExactQuotientFailed: exact quotient failed".into())
        }
        PolyError::NotInvertible => Error::Polynomial("NotInvertible: zero divisor".into()),
        PolyError::NotReversible => Error::Polynomial("NotReversible: not reversible".into()),
        PolyError::Domain(m) => Error::Polynomial(format!("DomainError: {m}")),
        PolyError::ZeroDivision => Error::ZeroDivision("division by zero".into()),
        PolyError::Memory => Error::Memory,
        PolyError::ShiftOverflow => Error::ShiftOverflow,
        PolyError::Overflow(m) => Error::Overflow(m),
        PolyError::Value(m) => Error::InvalidArgument(m),
        PolyError::Type(m) => Error::Type(m),
        PolyError::NotImplemented(m) => Error::NotImplemented(m),
        PolyError::Other(m) if m.starts_with("GeneratorsError: ") => Error::Polynomial(m),
        PolyError::Other(m) if m.starts_with("GeneratorsNeeded: ") => Error::Polynomial(m),
        PolyError::Other(m) if m.starts_with("Cannot unify") => {
            Error::Polynomial(format!("UnificationFailed: {m}"))
        }
        PolyError::Other(m) => Error::Polynomial(format!("CoercionFailed: {m}")),
        e => Error::Polynomial(e.to_string()),
    })
}

fn domain_error(msg: String) -> NativeError {
    NativeError::Core(Error::Polynomial(format!("DomainError: {msg}")))
}

/// The receiver domain.
fn this(ctx: &Ctx<'_>, a: &Args) -> Result<Dom> {
    dom(ctx, &a.value(0))
}

pub fn dom(ctx: &Ctx<'_>, v: &Value) -> Result<Dom> {
    ctx.domain(v)?.ok_or_else(|| {
        NativeError::Core(Error::Type(format!(
            "expected a domain, got {}",
            ctx.host.type_name(v)
        )))
    })
}

/// Generators: a name stands for its symbol (`ZZ['x']`).
pub fn gens(ctx: &Ctx<'_>, xs: &[Value]) -> Result<Vec<Gen>> {
    xs.iter()
        .map(|v| {
            let e = match ctx.string_value(v) {
                Some(_) => ctx.sympify_expr(v)?,
                None => ctx.convert(v)?,
            };
            Ok(ctx.core.expr_gen(&e))
        })
        .collect()
}

fn composite(k: &Dom, gs: Vec<Gen>, frac: bool) -> Dom {
    let r = PolyRing::new(gs, k.clone());
    if frac { Dom::Frac(r) } else { Dom::Poly(r) }
}

/// A monomial order given by name or as an order object (`lex`).
pub fn order_of(ctx: &Ctx<'_>, v: &Value) -> Result<MonomialOrder> {
    if let Some(order) = super::order_object15::canonical(ctx, v)? {
        return Ok(order);
    }
    let (name, text) = match v {
        Value::Builtin(n) => (n.to_string(), false),
        v => match ctx.string_value(v) {
            Some(s) => (s, true),
            None => (ctx.host.to_str(v)?, false),
        },
    };
    if text && MonomialOrder::from_name(&name).is_none() {
        return Err(NativeError::Core(Error::InvalidArgument(format!(
            "supported monomial orderings are 'lex', 'grlex' and 'grevlex', got '{name}'"
        ))));
    }
    MonomialOrder::from_name(&name).ok_or_else(|| {
        NativeError::Core(Error::NotImplemented(
            "only lex, grlex and grevlex rings are supported".into(),
        ))
    })
}

/// `K.poly_ring(*symbols, order=lex)` / `K.frac_field(...)`.
fn ring(ctx: &Ctx<'_>, a: &Args, frac: bool) -> Result<Value> {
    let k = this(ctx, a)?;
    let order = match a.given(2) {
        Some(v) => Some(order_of(ctx, v)?),
        None => None,
    };
    // Python's numbers are no generators. `K[0]` must fail, or the iteration
    // over `K` by index never ends.
    if a.varargs
        .iter()
        .any(|v| matches!(v, Value::Int(_) | Value::Float(_) | Value::Bool(_)))
    {
        return Err(NativeError::Core(Error::Polynomial(
            "GeneratorsError: expected a string, Symbol or expression or a non-empty sequence of strings, Symbols or expressions".into(),
        )));
    }
    let gs = gens(ctx, &a.varargs)?;
    Ok(Value::Domain(match order {
        Some(o) => {
            let r = PolyRing::with_order(gs, k, o);
            if frac { Dom::Frac(r) } else { Dom::Poly(r) }
        }
        None => composite(&k, gs, frac),
    }))
}

fn poly_ring(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    ring(ctx, a, false)
}

fn frac_field(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    ring(ctx, a, true)
}

/// `K.old_poly_ring(*symbols, order=...)`: global or local by its order;
/// an order other than a name or a plain order object (a product order)
/// is read by the host.
fn old_poly_ring(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let k = this(ctx, a)?;
    let order = a
        .varkw
        .iter()
        .rev()
        .find(|(n, _)| n == "order")
        .map(|(_, v)| v.clone());
    let o = match &order {
        None | Some(Value::None) => bela_polys::agca::ring::default_order(),
        Some(v @ (Value::Str(_) | Value::Builtin(_) | Value::Foreign(_))) => {
            let name = match v {
                Value::Builtin(n) => Some(n.to_string()),
                v => ctx.string_value(v),
            };
            match name.as_deref().and_then(MonomialOrder::from_name) {
                Some(m) => OldOrder::Mono(m),
                None if ctx.string_value(v).is_some() => {
                    return Err(NativeError::Core(Error::InvalidArgument(format!(
                        "supported monomial orderings are 'lex', 'grlex' and 'grevlex', got {}",
                        ctx.host.repr(v)?
                    ))));
                }
                None => return host_old_ring(ctx, a, order),
            }
        }
        Some(_) => return host_old_ring(ctx, a, order),
    };
    let gs = gens(ctx, &a.varargs)?;
    Ok(Value::Domain(
        bela_polys::agca::old_poly_ring(k, gs, o).map_err(perr)?,
    ))
}

fn host_old_ring(ctx: &Ctx<'_>, a: &Args, order: Option<Value>) -> Result<Value> {
    let mut args = vec![a.value(0)];
    args.extend(a.varargs.iter().cloned());
    let kw = order
        .map(|o| ("order".to_string(), o))
        .into_iter()
        .collect();
    ctx.host
        .call_function("sympy_bela._sympy_bela.polys.agca", "_old_poly_ring", args, kw)
}

/// `K.old_frac_field(*symbols)` (other keywords are ignored, as SymPy).
fn old_frac_field(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let k = this(ctx, a)?;
    let gs = gens(ctx, &a.varargs)?;
    Ok(Value::Domain(
        bela_polys::agca::old_frac_field(k, gs).map_err(perr)?,
    ))
}

/// `K.inject(*symbols)`.
fn inject(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let d = this(ctx, a)?;
    let gs = gens(ctx, &a.varargs)?;
    Ok(Value::Domain(match &d {
        Dom::Poly(r) | Dom::Frac(r) => {
            if r.symbols.iter().any(|g| gs.contains(g)) {
                let show = |xs: Vec<Value>| Value::Tuple(xs).py_str();
                let own = r
                    .symbols
                    .iter()
                    .map(|g| Value::Expr(ctx.core.gen_expr(g)))
                    .collect();
                return Err(NativeError::Core(Error::Polynomial(format!(
                    "GeneratorsError: common generators in {} and {}",
                    show(own)?,
                    show(a.varargs.clone())?
                ))));
            }
            let mut all = r.symbols.clone();
            all.extend(gs);
            composite(&r.dom, all, matches!(d, Dom::Frac(_)))
        }
        _ => composite(&d, gs, false),
    }))
}

fn drop_dom(d: &Dom, gs: &[Gen]) -> Dom {
    match d {
        Dom::Poly(r) | Dom::Frac(r) => {
            let rest: Vec<Gen> = r
                .symbols
                .iter()
                .filter(|g| !gs.contains(g))
                .cloned()
                .collect();
            let ground = drop_dom(&r.dom, gs);
            if rest.is_empty() {
                ground
            } else {
                composite(&ground, rest, matches!(d, Dom::Frac(_)))
            }
        }
        _ => d.clone(),
    }
}

/// `K.drop(*symbols)`.
fn drop(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let d = this(ctx, a)?;
    Ok(Value::Domain(drop_dom(&d, &gens(ctx, &a.varargs)?)))
}

/// `K0.unify(K1, symbols=None)` and `K0.unify_with_symbols(K1, symbols)`.
fn unify(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    unify_given(ctx, a, a.value(2))
}

/// `K0.unify_composite(K1)`.
fn unify_composite(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    unify_given(ctx, a, Value::None)
}

fn unify_given(ctx: &Ctx<'_>, a: &Args, symbols: Value) -> Result<Value> {
    let d = this(ctx, a)?;
    let k1 = dom(ctx, &a.value(1))?;
    if !symbols.is_none() {
        let items = match &symbols {
            Value::List(xs) | Value::Tuple(xs) => xs.clone(),
            v => ctx.host.iter_items(v, false)?.ok_or_else(|| {
                NativeError::Core(Error::Type(format!(
                    "'{}' object is not iterable",
                    ctx.host.type_name(v)
                )))
            })?,
        };
        let gs = gens(ctx, &items)?;
        let clash = |k: &Dom| match k {
            Dom::Poly(r) | Dom::Frac(r) => r.symbols.iter().any(|g| gs.contains(g)),
            _ => false,
        };
        if clash(&d) || clash(&k1) {
            return Err(NativeError::Core(Error::Polynomial(format!(
                "UnificationFailed: Cannot unify {} with {}, given {} generators",
                d.name(),
                k1.name(),
                Value::Tuple(items).py_str()?
            ))));
        }
    }
    let core = ctx.core;
    let r = d
        .unify_with(&k1, None, &|x: &Dom, y: &Dom| core.unify_algebraic(x, y))
        .map_err(perr)?;
    Ok(Value::Domain(r))
}

/// `K.get_ring()`.
fn get_ring(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let d = this(ctx, a)?;
    match d {
        Dom::FF(_) | Dom::CC(_) | Dom::EXRAW(_) | Dom::Alg(_) => Err(domain_error(format!(
            "there is no ring associated with {}",
            d.name()
        ))),
        _ => Ok(Value::Domain(d.get_ring())),
    }
}

/// `K.get_field()`.
fn get_field(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    Ok(Value::Domain(this(ctx, a)?.get_field()))
}

/// `K.get_exact()`.
fn get_exact(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    Ok(Value::Domain(this(ctx, a)?.get_exact()))
}

/// `f.get_domain()`: the poly's domain.
fn poly_get_domain(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let (p, _) = super::methods::recv(ctx, a)?;
    Ok(Value::Domain(p.dom.clone()))
}

domain_method!(
    ALGEBRAIC_FIELD,
    "algebraic_field",
    &[
        SELF,
        varargs("extension", Ty::Any),
        kwonly("alias", Ty::Any, Lit::None)
    ],
    algebraic_field
);
pub static RATIONAL_FIELD_ALGEBRAIC_FIELD: Op = Op::alias(
    &ALGEBRAIC_FIELD,
    "RationalField.algebraic_field",
    "sympy.polys.domains.rationalfield.RationalField.algebraic_field",
    "RationalField",
);
pub static INTEGER_RING_ALGEBRAIC_FIELD: Op = Op::alias(
    &ALGEBRAIC_FIELD,
    "IntegerRing.algebraic_field",
    "sympy.polys.domains.integerring.IntegerRing.algebraic_field",
    "IntegerRing",
);
pub static ALGEBRAIC_FIELD_ALGEBRAIC_FIELD: Op = Op::alias(
    &ALGEBRAIC_FIELD,
    "AlgebraicField.algebraic_field",
    "sympy.polys.domains.algebraicfield.AlgebraicField.algebraic_field",
    "AlgebraicField",
);

/// `K.algebraic_field(*extension, alias=None)`: `QQ<ext>` (`ZZ` through
/// its field; an algebraic field adds its own extension first).
fn algebraic_field(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let k = this(ctx, a)?;
    let k = match k {
        Dom::ZZ => Dom::QQ,
        Dom::QQ | Dom::Alg(_) => k,
        _ => {
            return Err(domain_error(format!(
                "Cannot create algebraic field over {}",
                k.name()
            )));
        }
    };
    let alias = a.value(1 + 1);
    if let Some(d) = ctx.host.algebraic_field_over(&k, &a.varargs, &alias)? {
        return Ok(Value::Domain(d));
    }
    // Retain the general AlgebraicNumber owner's stored minimal polynomial.
    // Projecting it to an Expr first loses this state (notably for CRootOf).
    if matches!(k, Dom::QQ) && a.varargs.len() == 1 {
        let extension = &a.varargs[0];
        if crate::object::instance::of(extension)
            .map(|instance| crate::object::instance::spec(&instance))
            .transpose()?
            .is_some_and(|spec| {
                crate::object::class::mro(spec).any(|s| s.name == "AlgebraicNumber")
            })
        {
            return super::domain_fields48::field_from_number(ctx, extension, &alias);
        }
    }
    let mut exts = match &k {
        Dom::Alg(f) => ctx.core.field_orig_ext(f),
        _ => vec![],
    };
    for v in &a.varargs {
        exts.push(ctx.sympify_expr(v)?);
    }
    if exts.is_empty() {
        return Err(NativeError::Core(Error::InvalidArgument(
            "Cannot compute primitive element for empty extension".into(),
        )));
    }
    let alias = if alias.is_none() {
        None
    } else if let Some(s) = ctx.string_value(&alias) {
        Some(ctx.core.symbol(&s))
    } else {
        Some(ctx.sympify_expr(&alias)?)
    };
    let core = ctx.core;
    let f = ctx.detached(|| core.nf_algebraic_field(&exts, alias))?;
    Ok(Value::Domain(Dom::Alg(f)))
}

domain_method!(
    UNIFY_WITH_SYMBOLS,
    "unify_with_symbols",
    &[
        pos("K0", Ty::Any),
        pos("K1", Ty::Any),
        pos("symbols", Ty::Any)
    ],
    unify
);
domain_method!(
    UNIFY_COMPOSITE,
    "unify_composite",
    &[pos("K0", Ty::Any), pos("K1", Ty::Any)],
    unify_composite
);

pub static SIMPLE_INJECT: Op = method(
    "SimpleDomain",
    "SimpleDomain.inject",
    "sympy.polys.domains.simpledomain.SimpleDomain.inject",
    &[SELF, varargs("gens", Ty::Any)],
    inject,
);
pub static GAUSSIAN_INJECT: Op = method(
    "GaussianDomain",
    "GaussianDomain.inject",
    "sympy.polys.domains.gaussiandomains.GaussianDomain.inject",
    &[SELF, varargs("gens", Ty::Any)],
    inject,
);
pub static GAUSSIAN_INTEGER_GET_RING: Op = Op::alias(
    &GET_RING,
    "GaussianIntegerRing.get_ring",
    "sympy.polys.domains.gaussiandomains.GaussianIntegerRing.get_ring",
    "GaussianIntegerRing",
);
pub static GAUSSIAN_RATIONAL_GET_FIELD: Op = Op::alias(
    &GET_FIELD,
    "GaussianRationalField.get_field",
    "sympy.polys.domains.gaussiandomains.GaussianRationalField.get_field",
    "GaussianRationalField",
);
pub static GAUSSIAN_RATIONAL_AS_ALGEBRAIC_FIELD: Op = method(
    "GaussianRationalField",
    "GaussianRationalField.as_AlgebraicField",
    "sympy.polys.domains.gaussiandomains.GaussianRationalField.as_AlgebraicField",
    &[SELF],
    as_algebraic_field,
);
pub static OLD_FRACTION_FIELD_GET_RING: Op = method(
    "OldFractionField",
    "OldFractionField.get_ring",
    "sympy.polys.domains.old_fractionfield.FractionField.get_ring",
    &[SELF],
    get_ring,
);
pub static OLD_RING_GET_FIELD: Op = Op::alias(
    &GET_FIELD,
    "PolynomialRingBase.get_field",
    "sympy.polys.domains.old_polynomialring.PolynomialRingBase.get_field",
    "PolynomialRingBase",
);

/// `QQ_I.as_AlgebraicField()`: `QQ<I>`.
fn as_algebraic_field(ctx: &Ctx<'_>, _: &Args) -> Result<Value> {
    let i = ctx.core.special(bela_core::Special::ImaginaryUnit);
    let core = ctx.core;
    let f = ctx.detached(|| core.nf_algebraic_field(&[i], None))?;
    Ok(Value::Domain(Dom::Alg(f)))
}

const SET_DOMAIN: &[Param] = &[SELF, pos("dom", Ty::Any)];
pub static COMPOSITE_SET_DOMAIN: Op = method(
    "CompositeDomain",
    "CompositeDomain.set_domain",
    "sympy.polys.domains.compositedomain.CompositeDomain.set_domain",
    &[SELF, pos("domain", Ty::Any)],
    set_domain,
);
pub static OLD_RING_SET_DOMAIN: Op = method(
    "PolynomialRingBase",
    "PolynomialRingBase.set_domain",
    "sympy.polys.domains.old_polynomialring.PolynomialRingBase.set_domain",
    SET_DOMAIN,
    set_domain,
);
pub static OLD_FRACTION_FIELD_SET_DOMAIN: Op = method(
    "OldFractionField",
    "OldFractionField.set_domain",
    "sympy.polys.domains.old_fractionfield.FractionField.set_domain",
    SET_DOMAIN,
    set_domain,
);

/// `K.set_domain(domain)`: the same composite domain over another ground
/// domain.
fn set_domain(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let d = this(ctx, a)?;
    let k = dom(ctx, &a.value(1))?;
    let over = |r: &PolyRing| PolyRing::with_order(r.symbols.clone(), k.clone(), r.order);
    Ok(Value::Domain(match &d {
        Dom::Poly(r) => Dom::Poly(over(r)),
        Dom::Frac(r) => Dom::Frac(over(r)),
        Dom::Agca(r) => r.set_domain(k).map_err(perr)?,
        _ => {
            return Err(NativeError::Core(Error::Attribute(format!(
                "'{}' object has no attribute 'set_domain'",
                ctx.host.type_name(&a.value(0))
            ))));
        }
    }))
}
