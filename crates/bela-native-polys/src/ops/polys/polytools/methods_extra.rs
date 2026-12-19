//! `Poly` methods that take host-shaped arguments (a mapping of
//! generators, a domain object or name): `eval`, `as_expr`, `replace`,
//! `reorder`, `set_domain`, `set_modulus` and `get_modulus`.
#[allow(unused_imports)]
use crate::{CtxPolysExt as _, HostPolysExt as _, ValueExt as _};
use bela_polytools::prelude::PolyApiDomainConversionContext as _;
use bela_polytools::prelude::PolyApiRepresentationContext as _;
use bela_polytools::prelude::PolyApiTransformsContext as _;
use bela_polytools::prelude::PolyFactorizationContext as _;
use bela_polytools::prelude::PolyMoreContext as _;
use bela_polytools::prelude::PolytoolsShapeContext as _;
#[allow(unused_imports)]
use bela_polytools::prelude::*;

use bela_core::Error;
use bela_core::Expr;
use bela_polys::domain::Dom;
use bela_polytools::poly::Poly;

use super::gcd::iterable;
use super::methods::{recv, wrap};
use super::options::Options;
use crate::bind::Args;
use crate::context::Ctx;
use crate::error::{NativeError, Result};
use crate::op::{Kernel, Lit, Op, Param, Ty, opt, pos, varargs, varkw};
use crate::value::Value;

const fn method(
    name: &'static str,
    sympy: &'static str,
    params: &'static [Param],
    k: Kernel,
) -> Op {
    Op::method(name, sympy, "Poly", params, Ty::Any, k)
}

macro_rules! poly_method {
    ($stat:ident, $name:literal, $params:expr, $kernel:ident) => {
        pub static $stat: Op = method(
            concat!("Poly.", $name),
            concat!("sympy.polys.polytools.Poly.", $name),
            $params,
            $kernel,
        );
    };
}

poly_method!(
    EVAL,
    "eval",
    &[
        pos("self", Ty::Any),
        pos("x", Ty::Any),
        opt("a", Ty::Any, Lit::None),
        opt("auto", Ty::Truthy, Lit::Bool(true)),
    ],
    eval
);
poly_method!(
    AS_EXPR,
    "as_expr",
    &[pos("f", Ty::Any), varargs("gens", Ty::Any)],
    as_expr
);
poly_method!(
    REPLACE,
    "replace",
    &[
        pos("f", Ty::Any),
        pos("x", Ty::Any),
        opt("y", Ty::Any, Lit::None),
        varkw("_ignore"),
    ],
    replace
);
poly_method!(
    REORDER,
    "reorder",
    &[pos("f", Ty::Any), varargs("gens", Ty::Any), varkw("args")],
    reorder
);
poly_method!(
    SET_DOMAIN,
    "set_domain",
    &[pos("f", Ty::Any), pos("domain", Ty::Any)],
    set_domain
);
poly_method!(
    SET_MODULUS,
    "set_modulus",
    &[pos("f", Ty::Any), pos("modulus", Ty::Any)],
    set_modulus
);
poly_method!(
    GET_MODULUS,
    "get_modulus",
    &[pos("f", Ty::Any)],
    get_modulus
);

/// The `(key, value)` pairs of a mapping argument (a host dict), or None
/// when `v` is not one.
fn mapping(ctx: &Ctx<'_>, v: &Value) -> Result<Option<Vec<(Value, Value)>>> {
    match v {
        Value::Dict(kv) => Ok(Some(kv.clone())),
        Value::Foreign(_) if ctx.host.type_name(v) == "dict" => {
            let items = ctx.host.call_method(v, "items", vec![], vec![])?;
            let pairs = iterable(ctx, &items)?.unwrap_or_default();
            pairs
                .into_iter()
                .map(|p| match p {
                    Value::Tuple(mut kv) if kv.len() == 2 => {
                        let v = kv.pop().expect("two");
                        Ok((kv.pop().expect("two"), v))
                    }
                    _ => Err(NativeError::Core(Error::Type("a mapping item".into()))),
                })
                .collect::<Result<Vec<_>>>()
                .map(Some)
        }
        _ => Ok(None),
    }
}

/// `f._gen_to_level(gen)`.
fn level(ctx: &Ctx<'_>, p: &Poly, v: &Value) -> Result<usize> {
    let g = match v {
        Value::Int(i) => ctx.core.integer(i.clone()),
        v => ctx.sympify_expr(v)?,
    };
    Ok(ctx.core.poly_gen_level(p, &g)?)
}

/// One `f.eval(gen, a)` step: a poly, or the value once no generator
/// is left.
fn eval_at(ctx: &Ctx<'_>, f: &Value, x: &Value, a: &Value, auto: bool) -> Result<Value> {
    let Some((p, pure)) = ctx.poly_of(f)? else {
        // SymPy calls `f.eval` again on what the last step returned.
        return Err(NativeError::Core(Error::Type(format!(
            "'{}' object has no attribute 'eval'",
            ctx.host.type_name(f)
        ))));
    };
    let j = level(ctx, &p, x)?;
    let a = ctx.sympify_expr(a)?;
    if !auto && bela_polytools::bridge::from_sympy(&a, &p.dom).is_err() {
        return Err(NativeError::Core(Error::Polynomial(format!(
            "DomainError: Cannot evaluate at {} in {}",
            bela_core::display::to_str(&a),
            p.dom.name()
        ))));
    }
    let core = ctx.core;
    Ok(match ctx.detached(|| core.poly_eval(&p, j, &a))? {
        Ok(q) => wrap(q, pure),
        Err(e) => Value::Expr(e),
    })
}

/// `eval(x, a=None, auto=True)`: at a generator, a sequence of values
/// for the generators in turn, or a mapping of generators to values.
fn eval(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let f = a.value(0);
    recv(ctx, a)?;
    let x = a.value(1);
    let auto = a.truthy(ctx, 3)?;
    match a.value(2) {
        Value::None => {}
        v => return eval_at(ctx, &f, &x, &v, auto),
    }
    if let Some(pairs) = mapping(ctx, &x)? {
        let mut g = f;
        for (generator, value) in pairs {
            g = eval_at(ctx, &g, &generator, &value, true)?;
        }
        return Ok(g);
    }
    if let Some(vs) = super::methods_more::tuple_items(&x) {
        let (p, _) = recv(ctx, a)?;
        if vs.len() > p.gens.len() {
            return Err(NativeError::Core(Error::InvalidArgument(
                "too many values provided".into(),
            )));
        }
        let mut g = f;
        for (generator, value) in p.gens.iter().zip(&vs) {
            g = eval_at(ctx, &g, &Value::Expr(generator.clone()), value, true)?;
        }
        return Ok(g);
    }
    eval_at(ctx, &f, &Value::int(0), &x, auto)
}

/// `as_expr(*gens)`: the expression, in other generators (or values)
/// when given, as a sequence or a mapping of the generators.
fn as_expr(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let (p, _) = recv(ctx, a)?;
    let c = ctx.core;
    if a.varargs.is_empty() {
        return Ok(Value::Expr(c.poly_as_expr(&p)));
    }
    let mut gens: Vec<Expr> = Vec::new();
    match (a.varargs.as_slice(), mapping(ctx, &a.varargs[0])?) {
        ([_], Some(pairs)) => {
            gens = p.gens.clone();
            for (g, v) in pairs {
                let ge = ctx.sympify_expr(&g)?;
                let Some(i) = gens.iter().position(|x| *x == ge) else {
                    return Err(NativeError::Core(Error::Polynomial(format!(
                        "GeneratorsError: {} doesn't have {} as generator",
                        ctx.host.to_str(&a.value(0))?,
                        ctx.host.to_str(&g)?
                    ))));
                };
                gens[i] = ctx.sympify_expr(&v)?;
            }
        }
        _ => {
            for g in &a.varargs {
                gens.push(ctx.sympify_expr(g)?);
            }
        }
    }
    let mut ts = Vec::new();
    for (m, k) in c.poly_as_dict(&p) {
        let mut fs = vec![k];
        for (g, e) in gens.iter().zip(&m) {
            fs.push(c.pow(g, &c.integer(*e as i64))?);
        }
        ts.push(c.mul(fs)?);
    }
    Ok(Value::Expr(c.add(ts)?))
}

/// The symbols of a composite domain (`dom.symbols`).
fn domain_symbols(dom: &Dom) -> Vec<Expr> {
    match dom {
        Dom::Poly(r) => r
            .symbols
            .iter()
            .map(bela_polytools::bridge::gen_expr)
            .collect(),
        Dom::Frac(f) => f
            .symbols
            .iter()
            .map(bela_polytools::bridge::gen_expr)
            .collect(),
        _ => vec![],
    }
}

fn replace(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let (p, pure) = recv(ctx, a)?;
    let (x, y) = match a.value(2) {
        Value::None => {
            if p.gens.len() != 1 {
                return Err(NativeError::Core(Error::Polynomial(
                    "syntax supported only in univariate case".into(),
                )));
            }
            (p.gens[0].clone(), ctx.sympify_expr(&a.value(1))?)
        }
        y => (ctx.sympify_expr(&a.value(1))?, ctx.sympify_expr(&y)?),
    };
    if x == y || !p.gens.contains(&x) {
        return Ok(a.value(0));
    }
    if !p.gens.contains(&y) && !domain_symbols(&p.dom).contains(&y) {
        let mut gens = p.gens.clone();
        let i = gens.iter().position(|g| *g == x).expect("a generator");
        gens[i] = y;
        return Ok(wrap(ctx.core.poly_with_gens(&p, gens), pure));
    }
    Err(NativeError::Core(Error::Polynomial(format!(
        "Cannot replace {} with {} in {}",
        bela_core::display::to_str(&x),
        bela_core::display::to_str(&y),
        ctx.host.to_str(&a.value(0))?
    ))))
}

fn reorder(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let (p, pure) = recv(ctx, a)?;
    let gens: Vec<Expr> = if a.varargs.is_empty() {
        let opt = Options::build(ctx, &[], &a.varkw)?.poly_opts();
        ctx.core.sort_gens_opts(p.gens.clone(), &opt.wrt, &opt.sort)
    } else {
        let gens = a
            .varargs
            .iter()
            .map(|g| ctx.sympify_expr(g))
            .collect::<Result<Vec<_>>>()?;
        let same = gens.len() == p.gens.len() && gens.iter().all(|g| p.gens.contains(g));
        if !same {
            return Err(NativeError::Core(Error::Polynomial(
                "generators list can differ only up to order of elements".into(),
            )));
        }
        gens
    };
    let perm: Vec<usize> = gens
        .iter()
        .map(|g| p.gens.iter().position(|h| h == g).expect("same set"))
        .collect();
    Ok(wrap(ctx.core.poly_reorder(&p, &perm), pure))
}

fn set_domain(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let (p, pure) = recv(ctx, a)?;
    let gens: Vec<Value> = p.gens.iter().cloned().map(Value::Expr).collect();
    let opt = Options::build(ctx, &gens, &[("domain".to_string(), a.value(1))])?;
    let dom = opt.domain().ok_or_else(|| {
        NativeError::Core(Error::Polynomial("OptionError: a domain expected".into()))
    })?;
    Ok(wrap(ctx.core.poly_set_domain(&p, &dom)?, pure))
}

fn set_modulus(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let (p, pure) = recv(ctx, a)?;
    let opt = Options::build(ctx, &[], &[("modulus".to_string(), a.value(1))])?;
    let dom = opt.domain().ok_or_else(|| {
        NativeError::Core(Error::Polynomial("OptionError: a modulus expected".into()))
    })?;
    Ok(wrap(ctx.core.poly_set_domain(&p, &dom)?, pure))
}

fn get_modulus(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let (p, _) = recv(ctx, a)?;
    match &p.dom {
        Dom::FF(f) => Ok(Value::Expr(
            ctx.core.integer(bela_core::Integer::from_big(f.p.clone())),
        )),
        _ => Err(NativeError::Core(Error::Polynomial(
            "not a polynomial over a Galois field".into(),
        ))),
    }
}
