//! `horner`, `symmetrize` and `viete` of `sympy.polys.polyfuncs`, over
//! the engine's (`bela_polytools::polyfuncs`).
#[allow(unused_imports)]
use crate::{CtxPolysExt as _, HostPolysExt as _, ValueExt as _};
use bela_polytools::prelude::OptionsConstructContext as _;
use bela_polytools::prelude::PolyApiRepresentationContext as _;
use bela_polytools::prelude::PolyfuncsContext as _;
#[allow(unused_imports)]
use bela_polytools::prelude::*;

use bela_core::{Error, Expr};

use super::gcd::iterable;
use super::options::{Options, allowed_flags};
use super::polify::{Failed, computation_failed, from_poly};
use crate::bind::Args;
use crate::context::Ctx;
use crate::error::{NativeError, Result};
use crate::op::{Lit, Op, Ty, opt, pos, varargs, varkw};
use crate::value::Value;

pub static HORNER: Op = Op::function(
    "horner",
    "sympy.polys.polyfuncs.horner",
    &[pos("f", Ty::Expr), varargs("gens", Ty::Expr), varkw("args")],
    Ty::Any,
    horner,
);
pub static SYMMETRIZE: Op = Op::function(
    "symmetrize",
    "sympy.polys.polyfuncs.symmetrize",
    &[pos("F", Ty::Expr), varargs("gens", Ty::Expr), varkw("args")],
    Ty::Any,
    symmetrize,
);
pub static VIETE: Op = Op::function(
    "viete",
    "sympy.polys.polyfuncs.viete",
    &[
        pos("f", Ty::Expr),
        opt("roots", Ty::Any, Lit::None),
        varargs("gens", Ty::Expr),
        varkw("args"),
    ],
    Ty::Any,
    viete,
);

fn pair(a: Expr, b: Expr) -> Value {
    Value::Tuple(vec![Value::Expr(a), Value::Expr(b)])
}

/// `horner(f, *gens, **args)`.
fn horner(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let f = ctx.sympify_expr(&a.value(0))?;
    allowed_flags(&a.varkw, &[])?;
    let o = Options::build(ctx, &a.varargs, &a.varkw)?.poly_opts();
    let core = ctx.core;
    Ok(Value::Expr(ctx.detached(|| core.horner(&f, &o))?))
}

/// `symmetrize(F, *gens, **args)` (flags `formal` and `symbols`).
fn symmetrize(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    allowed_flags(&a.varkw, &["formal", "symbols"])?;
    let mut args = a.varkw.clone();
    let mut pop = |name: &str| -> Option<Value> {
        args.iter()
            .position(|(k, _)| k == name)
            .map(|i| args.remove(i).1)
    };
    let formal = match pop("formal") {
        Some(v) => ctx.truthy(&v)?,
        None => false,
    };
    let symbols = match pop("symbols").filter(|s| !s.is_none()) {
        Some(s) => {
            let items = iterable(ctx, &s)?.ok_or_else(|| {
                NativeError::Core(Error::Type(format!(
                    "'{}' object is not iterable",
                    ctx.host.type_name(&s)
                )))
            })?;
            Some(
                items
                    .iter()
                    .map(|x| ctx.convert(x))
                    .collect::<Result<Vec<_>>>()?,
            )
        }
        None => None,
    };
    let f = a.value(0);
    let given = iterable(ctx, &f)?;
    let is_iterable = given.is_some();
    let fs = given
        .unwrap_or_else(|| vec![f.clone()])
        .iter()
        .map(|x| ctx.sympify_expr(x))
        .collect::<Result<Vec<_>>>()?;
    let o = Options::build(ctx, &a.varargs, &args)?.poly_opts();
    let core = ctx.core;
    let (results, pairs) = ctx.detached(|| core.symmetrize(&fs, &o, symbols.as_deref(), formal))?;
    let mut out: Vec<Value> = results.into_iter().map(|(p, r)| pair(p, r)).collect();
    let subs = Value::List(pairs.into_iter().map(|(p, r)| pair(p, r)).collect());
    let result = if is_iterable {
        Value::List(out)
    } else {
        out.remove(0)
    };
    if !formal {
        return Ok(result);
    }
    if is_iterable {
        return Ok(Value::Tuple(vec![result, subs]));
    }
    let Value::Tuple(mut items) = result else {
        unreachable!("a pair")
    };
    items.push(subs);
    Ok(Value::Tuple(items))
}

/// `viete(f, roots=None, *gens, **args)`.
fn viete(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    allowed_flags(&a.varkw, &[])?;
    let mut gens = a.varargs.clone();
    let mut roots = a.given(1).filter(|r| !r.is_none()).cloned();
    if let Some(r) = &roots {
        // `if roots.is_Basic or hasattr(roots, 'free_symbols')`: a
        // generator given second.
        let is_basic = match &(r) {
            Value::Expr(_) => true,
            Value::Payload(__n16_payload_0)
                if crate::models::transport::POLY
                    .borrow(&__n16_payload_0)
                    .is_some_and(|__n16_data| matches!(__n16_data, _)) =>
            {
                let _ = crate::models::transport::POLY
                    .borrow(&__n16_payload_0)
                    .expect("checked descriptor");
                true
            }
            _ => false,
        };
        if is_basic {
            gens.insert(0, r.clone());
            roots = None;
        }
    }
    let opt = Options::build(ctx, &gens, &a.varkw)?;
    let f = a.value(0);
    let p = match ctx.poly_of(&f)? {
        Some((p, _)) => from_poly(ctx, &p, &opt)?,
        None => {
            let e = ctx.sympify_expr(&f)?;
            let core = ctx.core;
            let o = opt.poly_opts();
            match ctx.detached(|| core.poly_new_opts(&e, &o)) {
                Ok(p) => p,
                Err(Error::Polynomial(m)) if m.starts_with("GeneratorsNeeded") => {
                    return Err(computation_failed(ctx, "viete", 1, &Failed(vec![f])));
                }
                Err(e) => return Err(e.into()),
            }
        }
    };
    let roots = match roots {
        Some(r) => {
            // `take(roots, n)`: at most the degree's number of roots.
            let n = ctx.core.poly_degree(&p, 0).unwrap_or(0).max(0) as usize;
            let items = iterable(ctx, &r)?.ok_or_else(|| {
                NativeError::Core(Error::Type(format!(
                    "'{}' object is not iterable",
                    ctx.host.type_name(&r)
                )))
            })?;
            Some(
                items
                    .iter()
                    .take(n)
                    .map(|x| ctx.convert(x))
                    .collect::<Result<Vec<_>>>()?,
            )
        }
        None => None,
    };
    let pairs = ctx.core.viete(&p, roots.as_deref())?;
    Ok(Value::List(
        pairs.into_iter().map(|(a, b)| pair(a, b)).collect(),
    ))
}
