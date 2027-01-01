//! The `Poly` and `PurePoly` constructors (`Poly(rep, *gens, **args)`)
//! and `Poly.from_dict`/`from_list`/`from_poly`/`from_expr`: SymPy's
//! `Poly.__new__` over values (a domain element, a poly, a dict or an
//! iterable of coefficients, a string, an expression).
#[allow(unused_imports)]
use crate::ValueExt as _;
#[allow(unused_imports)]
use crate::{CtxPolysExt as _, HostPolysExt as _, ValueExt as _};
use bela_polytools::prelude::OptionsConstructContext as _;
#[allow(unused_imports)]
use bela_polytools::prelude::*;

use bela_core::{Compound, Error, Expr, Node};
use bela_polys::domain::{Coef, Dom};

use super::options::Options;
use crate::bind::Args;
use crate::context::{Ctx, Items};
use crate::error::{NativeError, Result};
use crate::op::{Op, Ty, pos, varargs, varkw};
use crate::value::Value;

const CLS_PARAMS: &[crate::op::Param] = &[
    pos("cls", Ty::Any),
    pos("rep", Ty::Any),
    varargs("gens", Ty::Any),
    varkw("args"),
];

/// `Poly.__new__(cls, rep, *gens, **args)`: the constructor of `Poly` and
/// `PurePoly` (`cls`; C names the class).
pub static POLY_NEW: Op = Op::method(
    "Poly.__new__",
    "sympy.polys.polytools.Poly.__new__",
    "Poly",
    CLS_PARAMS,
    Ty::Any,
    poly_new,
);

macro_rules! from_op {
    ($stat:ident, $name:literal, $kernel:ident) => {
        pub static $stat: Op = Op::method(
            concat!("Poly.", $name),
            concat!("sympy.polys.polytools.Poly.", $name),
            "Poly",
            CLS_PARAMS,
            Ty::Any,
            $kernel,
        )
        .classmethod();
    };
}

from_op!(POLY_FROM_DICT, "from_dict", from_dict);
from_op!(POLY_FROM_LIST, "from_list", from_list);
from_op!(POLY_FROM_POLY, "from_poly", from_poly);
from_op!(POLY_FROM_EXPR, "from_expr", from_expr);

fn poly_new(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let pure = pure_class(ctx, &a.value(0))?;
    new(ctx, &a.value(1), &a.varargs, &a.varkw, pure)
}

/// Whether a classmethod's receiver is `PurePoly` (or a subclass the host
/// names so); C passes the class by name.
fn pure_class(ctx: &Ctx<'_>, cls: &Value) -> Result<bool> {
    let name = match ctx.string_value(cls) {
        Some(s) => s,
        None => match cls {
            Value::Class(n) => n.to_string(),
            v => ctx.host.to_str(v)?,
        },
    };
    Ok(name == "PurePoly" || name.ends_with(".PurePoly'>"))
}

/// `_gens(gens, args)`: the generators given positionally, or as
/// `gens=` (taken out of the options).
fn gens_of(a: &Args) -> (Vec<Value>, Vec<(String, Value)>) {
    let mut kw = a.varkw.clone();
    let mut gens = a.varargs.clone();
    if let Some(i) = kw.iter().position(|(k, _)| k == "gens") {
        let (_, g) = kw.remove(i);
        if !g.is_none() && gens.is_empty() {
            gens = match g {
                Value::List(xs) | Value::Tuple(xs) => xs,
                g => vec![g],
            };
        }
    }
    (gens, kw)
}

fn from_dict(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let pure = pure_class(ctx, &a.value(0))?;
    let rep = a.value(1);
    let rep = match ctx.items(&rep)? {
        Some(Items::Mapping(kv)) => Value::Dict(kv),
        _ => {
            return Err(NativeError::Core(Error::Type(format!(
                "'{}' object is not iterable",
                ctx.host.type_name(&rep)
            ))));
        }
    };
    let (gens, kw) = gens_of(a);
    new(ctx, &rep, &gens, &kw, pure)
}

fn from_list(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let pure = pure_class(ctx, &a.value(0))?;
    let rep = Value::List(items(ctx, &a.value(1))?);
    let (gens, kw) = gens_of(a);
    new(ctx, &rep, &gens, &kw, pure)
}

fn from_poly(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let pure = pure_class(ctx, &a.value(0))?;
    let (gens, kw) = gens_of(a);
    new(ctx, &a.value(1), &gens, &kw, pure)
}

fn from_expr(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let pure = pure_class(ctx, &a.value(0))?;
    let rep = ctx.sympify(&a.value(1))?;
    if symbolic_tuple(&rep).is_some() {
        return Err(poly_error(
            "PolynomialError",
            "expression must be of type Expr",
        ));
    }
    let (gens, kw) = gens_of(a);
    new(ctx, &rep, &gens, &kw, pure)
}

fn symbolic_tuple(v: &Value) -> Option<Vec<Value>> {
    if let Value::Expr(e) = v
        && let Node::Compound(Compound::Tuple, items) = e.node()
    {
        return Some(items.iter().cloned().map(Value::Expr).collect());
    }
    None
}

fn items(ctx: &Ctx<'_>, v: &Value) -> Result<Vec<Value>> {
    match v {
        Value::List(xs) | Value::Tuple(xs) | Value::Set(xs) => Ok(xs.clone()),
        Value::Dict(kv) => Ok(kv.iter().map(|(k, _)| k.clone()).collect()),
        v if let Some(xs) = symbolic_tuple(v) => Ok(xs),
        v => ctx.host.iter_items(v, false)?.ok_or_else(|| {
            NativeError::Core(Error::Type(format!(
                "'{}' object is not iterable",
                ctx.host.type_name(v)
            )))
        }),
    }
}

fn poly_error(cls: &str, msg: &str) -> NativeError {
    NativeError::Core(Error::Polynomial(format!("{cls}: {msg}")))
}

/// A domain element SymPy's `Poly` takes as one (`DomainElement`s: not
/// Python's `int`, `PythonMPQ`, `mpf`, `mpc` or an expression).
fn domain_element(ctx: &Ctx<'_>, v: &Value) -> Result<Option<(Dom, Coef)>> {
    let e = match v {
        Value::Payload(__n16_payload_0)
            if crate::models::transport::ELEM
                .borrow(&__n16_payload_0)
                .is_some_and(|__n16_data| matches!(__n16_data, _)) =>
        {
            let _ = crate::models::transport::ELEM
                .borrow(&__n16_payload_0)
                .expect("checked descriptor");
            crate::elements::element_of(ctx, v)?
        }
        Value::Foreign(_) => crate::elements::element_of(ctx, v)?,
        Value::Shared(_) => crate::elements::element_of(ctx, v)?,
        _ => None,
    };
    Ok(e.filter(|(d, _)| {
        !matches!(
            d,
            Dom::ZZ | Dom::QQ | Dom::RR(_) | Dom::CC(_) | Dom::EX(_) | Dom::EXRAW(_)
        )
    }))
}

/// Domain inference accepts retained exact numbers via their Rational
/// protocol (as ZZ.from_sympy and QQ.from_sympy do in SymPy).
fn coefficient_expr(ctx: &Ctx<'_>, v: &Value) -> Result<Expr> {
    let value = ctx.sympify(v)?;
    if matches!(value, Value::Foreign(_)) && ctx.host.flag(&value, "is_Rational") {
        let read = |name| {
            let field = ctx.host.get_attr(&value, name)?;
            crate::context::readers::integer(ctx, &field)
        };
        let p = read("p")?;
        if ctx.host.flag(&value, "is_Integer") {
            return Ok(ctx.core.integer(bela_core::Integer::from(p)));
        }
        return Ok(ctx.core.rational(p, read("q")?)?);
    }
    ctx.convert(&value)
}

/// The expression of a dict or list of coefficients
/// (`_from_dict_or_list`).
fn coeffs_expr(ctx: &Ctx<'_>, terms: &[(Vec<Value>, Value)], gens: &[Expr]) -> Result<Expr> {
    let c = ctx.core;
    let mut out = vec![];
    for (monom, coeff) in terms {
        if monom.len() != gens.len() {
            // SymPy unpacks each monomial into the generators' exponents.
            return Err(NativeError::Core(Error::InvalidArgument(format!(
                "{} values to unpack (expected {}, got {})",
                if monom.len() < gens.len() {
                    "not enough"
                } else {
                    "too many"
                },
                gens.len(),
                monom.len()
            ))));
        }
        let mut factors = vec![coefficient_expr(ctx, coeff)?];
        for (g, e) in gens.iter().zip(monom) {
            factors.push(c.pow(g, &ctx.sympify_expr(e)?)?);
        }
        out.push(c.mul(factors)?);
    }
    Ok(c.add(out)?)
}

/// `Poly._from_dict`/`_from_list` with natural monomials: the poly over
/// the `domain` option or the domain of the coefficients.
fn from_coeffs(
    ctx: &Ctx<'_>,
    terms: &[(Vec<Value>, Value)],
    opt: &Options,
) -> Result<Option<bela_polytools::poly::Poly>> {
    let opts = opt.poly_opts();
    let n = opts.gens.len();
    let mut monoms = vec![];
    for (m, _) in terms {
        let m: Option<Vec<usize>> = m
            .iter()
            .map(|e| match e {
                Value::Int(i) => i.to_i64().and_then(|x| usize::try_from(x).ok()),
                _ => None,
            })
            .collect();
        match m.filter(|m| m.len() == n) {
            Some(m) => monoms.push(m),
            None => return Ok(None),
        }
    }
    let coeffs = terms
        .iter()
        .map(|(_, c)| coefficient_expr(ctx, c))
        .collect::<Result<Vec<_>>>()?;
    let core = ctx.core;
    let gens = opts.gens.clone();
    let p = ctx.detached(|| -> bela_core::Result<bela_polytools::poly::Poly> {
        let (dom, cs) = core.construct_domain_opts(&coeffs, &opts)?;
        let terms: Vec<_> = monoms.into_iter().zip(cs).collect();
        let rep = bela_polys::densebasic::dmp_from_dict(&terms, n - 1, &dom);
        Ok(bela_polytools::poly::Poly { rep, gens, dom })
    })?;
    Ok(Some(p))
}

/// `Poly(rep, *gens, **args)` (`PurePoly` with `pure`).
pub fn new(
    ctx: &Ctx<'_>,
    rep: &Value,
    gens: &[Value],
    args: &[(String, Value)],
    pure: bool,
) -> Result<Value> {
    let opt = Options::build(ctx, gens, args)?;
    if opt.contains("order") {
        return Err(NativeError::Core(Error::NotImplemented(
            "'order' keyword is not implemented yet".into(),
        )));
    }
    let out = |p: bela_polytools::poly::Poly| Ok(Value::poly(p, pure));
    // A host element of the `domain` option's type (an old polynomial
    // ring's `DMP`), read as the host reads it.
    let host_element = match (rep, opt.domain().filter(|_| opt.contains("domain"))) {
        (Value::Foreign(_), Some(k)) => ctx.host.domain_element_in(rep, &k)?.map(|c| (k, c)),
        (Value::Payload(__n16_payload_0), Some(k))
            if crate::models::transport::DENSE_POLYNOMIAL
                .borrow(&__n16_payload_0)
                .is_some() =>
        {
            let f = crate::models::transport::DENSE_POLYNOMIAL
                .borrow(&__n16_payload_0)
                .expect("checked descriptor");
            crate::elements::dense_in_global_ring(f, &k).map(|c| (k, c))
        }
        _ => None,
    };
    if let Some((k0, c)) = host_element.map_or_else(|| domain_element(ctx, rep), |e| Ok(Some(e)))? {
        // `domain.to_sympy(domain.convert(rep))`, then the constant poly.
        let Some(k) = opt.domain().filter(|_| opt.contains("domain")) else {
            return Err(NativeError::Core(Error::Attribute(
                "'NoneType' object has no attribute 'convert'".into(),
            )));
        };
        let c = crate::elements::convert_coef(ctx, &c, &k, &k0)?;
        let e = crate::elements::to_expr(&crate::value::Element {
            rational_source: Default::default(),
            parent: None,
            dom: k,
            coef: c,
        });
        return new(ctx, &Value::Expr(e), gens, args, pure);
    }
    if let Some((p, _)) = ctx.poly_of(rep)? {
        return out(super::polify::from_poly(ctx, &p, &opt)?);
    }
    let gen_exprs = opt.gens();
    // A host object is read once (an iterator is consumed by reading it).
    let (dict, seq) = match rep {
        Value::Dict(kv) => (Some(kv.clone()), None),
        Value::List(xs) | Value::Tuple(xs) | Value::Set(xs) => (None, Some(xs.clone())),
        v if let Some(xs) = symbolic_tuple(v) => (None, Some(xs)),
        Value::Foreign(_) if ctx.string_value(rep).is_none() => match ctx.items(rep)? {
            Some(Items::Mapping(kv)) => (Some(kv), None),
            Some(Items::Sequence(xs) | Items::Set(xs)) => (None, Some(xs)),
            None => (None, None),
        },
        _ => (None, None),
    };
    if dict.is_some() || seq.is_some() {
        if gen_exprs.is_empty() {
            return Err(poly_error(
                "GeneratorsNeeded",
                if dict.is_some() {
                    "Cannot initialize from 'dict' without generators"
                } else {
                    "Cannot initialize from 'list' without generators"
                },
            ));
        }
        let terms: Vec<(Vec<Value>, Value)> = match (dict, seq) {
            (Some(kv), _) => kv
                .into_iter()
                .map(|(m, c)| {
                    let m = match m {
                        Value::Tuple(xs) => xs,
                        m => symbolic_tuple(&m).unwrap_or_else(|| vec![m]),
                    };
                    (m, c)
                })
                .collect(),
            (None, Some(xs)) => {
                if gen_exprs.len() != 1 {
                    return Err(poly_error(
                        "MultivariatePolynomialError",
                        "'list' representation not supported",
                    ));
                }
                let n = xs.len();
                xs.into_iter()
                    .enumerate()
                    .map(|(i, c)| (vec![Value::int((n - 1 - i) as i64)], c))
                    .collect()
            }
            (None, None) => unreachable!(),
        };
        if let Some(p) = from_coeffs(ctx, &terms, &opt)? {
            return out(p);
        }
        let e = coeffs_expr(ctx, &terms, &gen_exprs)?;
        return out(ctx.core.poly_new_opts(&e, &opt.poly_opts())?);
    }
    let e = match ctx.string_value(rep) {
        Some(_) => {
            let o = crate::context::SympifyOptions {
                evaluate: Some(false),
                ..Default::default()
            };
            let v = ctx.host.sympify_with(ctx.core, rep, &o)?;
            ctx.sympify_expr(&v)?
        }
        None => ctx.sympify_expr(rep)?,
    };
    let opts = opt.poly_opts();
    let core = ctx.core;
    out(ctx.detached(|| core.poly_new_opts(&e, &opts))?)
}

/// `gff(f, *gens, **args)`: SymPy has no symbolic greatest factorial
/// factorization and raises `NotImplementedError`; so does bela.
pub static GFF: Op = Op::function(
    "gff",
    "sympy.polys.polytools.gff",
    &[pos("f", Ty::Any), varargs("gens", Ty::Any), varkw("args")],
    Ty::Any,
    gff,
);

fn gff(_: &Ctx<'_>, _: &Args) -> Result<Value> {
    Err(NativeError::Core(Error::NotImplemented(
        "symbolic falling factorial".into(),
    )))
}
