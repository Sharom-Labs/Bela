//! `sympy.polys.polyroots.roots` and `Poly.match`.
#[allow(unused_imports)]
use crate::{CtxPolysExt as _, HostPolysExt as _, ValueExt as _};
use bela_polytools::prelude::PolyApiContext as _;
use bela_polytools::prelude::PolyFactorizationContext as _;
use bela_polytools::prelude::RootofContext as _;
use bela_polytools::prelude::RootsContext as _;
use bela_polytools::prelude::RootsOptionsContext as _;
use bela_polytools::prelude::RootsResultsContext as _;
#[allow(unused_imports)]
use bela_polytools::prelude::*;

use bela_core::{Error, Expr, Number};

use crate::bind::Args;
use crate::context::{Ctx, Items};
use crate::error::{NativeError, Result};
use crate::op::{Lit, Op, Ty, kwonly, opt, pos, varargs, varkw};
use crate::value::Value;

pub static ROOTS: Op = Op::function(
    "roots",
    "sympy.polys.polyroots.roots",
    &[
        pos("f", Ty::Expr),
        varargs("gens", Ty::Expr),
        kwonly("auto", Ty::Truthy, Lit::Bool(true)),
        kwonly("cubics", Ty::Truthy, Lit::Bool(true)),
        kwonly("trig", Ty::Truthy, Lit::Bool(false)),
        kwonly("quartics", Ty::Truthy, Lit::Bool(true)),
        kwonly("quintics", Ty::Truthy, Lit::Bool(false)),
        kwonly("multiple", Ty::Truthy, Lit::Bool(false)),
        kwonly("filter", Ty::Any, Lit::None),
        kwonly("predicate", Ty::Any, Lit::None),
        kwonly("strict", Ty::Truthy, Lit::Bool(false)),
        varkw("flags"),
    ],
    Ty::Any,
    roots,
);

pub static POLY_MATCH: Op = Op::method(
    "Poly.match",
    "sympy.polys.polytools.Poly.match",
    "Poly",
    &[pos("f", Ty::Any), varargs("args", Ty::Any), varkw("kwargs")],
    Ty::Any,
    poly_match,
);

pub static ROOTOF: Op = Op::function(
    "rootof",
    "sympy.polys.rootoftools.rootof",
    &[
        pos("f", Ty::Any),
        pos("x", Ty::Expr),
        opt("index", Ty::Any, Lit::None),
        opt("radicals", Ty::Truthy, Lit::Bool(true)),
        opt("expand", Ty::Truthy, Lit::Bool(true)),
    ],
    Ty::Any,
    rootof,
);

/// `rootof(f, x, index=None, radicals=True, expand=True)`: the
/// `index`-th root (`CRootOf`, or radicals); `rootof(f, i)` takes `x` as
/// the index.
fn rootof(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    crootof(
        ctx,
        &a.value(0),
        a.expr(ctx, 1)?,
        a.value(2),
        a.truthy(ctx, 3)?,
    )
}

/// `CRootOf(f, x, index, radicals=radicals)` (SymPy's
/// `ComplexRootOf.__new__`, which `rootof` and `RootOf` call), with `x`
/// sympified.
pub fn crootof(ctx: &Ctx<'_>, f: &Value, x: Expr, index_v: Value, radicals: bool) -> Result<Value> {
    let (x, index) = if index_v.is_none() && matches!(x.as_number(), Some(Number::Integer(_))) {
        (None, Some(x))
    } else if index_v.is_none() {
        (Some(x), None)
    } else {
        (Some(x), Some(ctx.sympify_expr(&index_v)?))
    };
    let index = match index.as_ref().and_then(|i| i.as_number()) {
        Some(Number::Integer(n)) => n,
        _ => {
            let shown = match &index {
                Some(i) => ctx.host.to_str(&Value::Expr(i.clone()))?,
                None => "None".into(),
            };
            return Err(NativeError::Core(Error::InvalidArgument(format!(
                "expected an integer root index, got {shown}"
            ))));
        }
    };
    let core = ctx.core;
    let r = match ctx.poly_of(f)? {
        Some((p, _)) => ctx.detached(|| {
            core.crootof_new_index(
                bela_polytools::rootof::PolyArg::Poly(&p),
                x.as_ref(),
                index,
                radicals,
            )
        })?,
        None => {
            let e = ctx.sympify_expr(f)?;
            ctx.detached(|| {
                core.crootof_new_index(
                    bela_polytools::rootof::PolyArg::Expr(&e),
                    x.as_ref(),
                    index,
                    radicals,
                )
            })?
        }
    };
    Ok(Value::Expr(r))
}

/// `f.as_expr().match(*args, **kwargs)`.
fn poly_match(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let (p, _) = super::methods::recv(ctx, a)?;
    let e = ctx.core.poly_as_expr(&p);
    let kw = a
        .varkw
        .iter()
        .map(|(k, v)| (k.as_str(), v.clone()))
        .collect();
    let mut pos = vec![Value::Expr(e)];
    pos.extend(a.varargs.iter().cloned());
    crate::bind::run_op(ctx, &crate::ops::basic::MATCH, pos, kw)
}

/// A root as SymPy holds it: a Python `int` where SymPy's `+/-1`
/// heuristic inserted an integer literal.
fn root_value(e: &Expr, literal: bool) -> Value {
    match e.as_number() {
        Some(Number::Integer(i)) if literal => Value::Int(i.clone()),
        _ => Value::Expr(e.clone()),
    }
}

/// `roots(f, *gens, ...)`: the roots in radicals of a univariate
/// polynomial (a coefficient list, a `Poly` or an expression) as
/// `{root: multiplicity}`, or the list of roots with `multiple=True`;
/// `filter` and `predicate` select among them.
fn roots(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    if !a.varkw.is_empty() {
        let mut names: Vec<&str> = a.varkw.iter().map(|(k, _)| k.as_str()).collect();
        names.sort();
        let shown = names
            .iter()
            .map(|n| format!("'{n}'"))
            .collect::<Vec<_>>()
            .join(", ");
        return Err(NativeError::Core(Error::NotImplemented(format!(
            "roots with options [{shown}]"
        ))));
    }
    let opts = bela_polytools::roots::RootsOpts {
        auto: a.truthy(ctx, 2)?,
        cubics: a.truthy(ctx, 3)?,
        trig: a.truthy(ctx, 4)?,
        quartics: a.truthy(ctx, 5)?,
        quintics: a.truthy(ctx, 6)?,
    };
    let multiple = a.truthy(ctx, 7)?;
    let filter = a.value(8);
    let predicate = a.value(9);
    let strict = a.truthy(ctx, 10)?;
    let f = a.value(0);
    let core = ctx.core;
    let raw = if let Value::List(cs) = &f {
        if !a.varargs.is_empty() {
            return Err(NativeError::Core(Error::InvalidArgument(
                "redundant generators given".into(),
            )));
        }
        let x = core.dummy(Some("x"), &[], None)?;
        let n = cs.len() as i64 - 1;
        let mut terms = vec![];
        for (i, c) in cs.iter().enumerate() {
            let c = ctx.sympify_expr(c)?;
            let p = core.pow(&x, &core.integer(bela_core::Integer::from(n - i as i64)))?;
            terms.push(core.mul([c, p])?);
        }
        let e = core.add(terms)?;
        let p = core.poly_new_opt(&e, std::slice::from_ref(&x), None, true)?;
        ctx.detached(|| core.roots_poly(&p, opts, false))?
    } else if let Some((p, _)) = ctx.poly_of(&f)? {
        let p = if a.varargs.is_empty() {
            p
        } else {
            let opt = super::options::Options::build(ctx, &a.varargs, &[])?;
            super::polify::from_poly(ctx, &p, &opt)?
        };
        ctx.detached(|| core.roots_poly(&p, opts, true))?
    } else {
        let mut gens = a.varargs.clone();
        if gens.len() == 1
            && let Some(Items::Sequence(xs) | Items::Set(xs)) = ctx.items(&gens[0])?
        {
            gens = xs;
        }
        let gens = gens
            .iter()
            .map(|g| ctx.sympify_expr(g))
            .collect::<Result<Vec<_>>>()?;
        for (i, g) in gens.iter().enumerate() {
            if gens[..i].contains(g) {
                let shown = Value::Tuple(gens.iter().cloned().map(Value::Expr).collect());
                return Err(NativeError::Core(Error::Polynomial(format!(
                    "GeneratorsError: duplicated generators: {}",
                    shown.py_str()?
                ))));
            }
        }
        let e = ctx.sympify_expr(&f)?;
        match ctx.detached(|| core.roots_expr(&e, &gens, opts))? {
            Some(raw) => raw,
            None => {
                return Ok(if multiple {
                    Value::List(vec![])
                } else {
                    Value::Dict(vec![])
                });
            }
        }
    };
    let filter = if filter.is_none() {
        None
    } else {
        match ctx.string_value(&filter) {
            Some(s) => Some(s),
            None => {
                return Err(NativeError::Core(Error::InvalidArgument(format!(
                    "Invalid filter: {}",
                    ctx.host.to_str(&filter)?
                ))));
            }
        }
    };
    let failure: std::cell::RefCell<Option<NativeError>> = Default::default();
    let mut call = |e: &Expr, literal: bool| -> bela_core::Result<bool> {
        let r = ctx
            .host
            .call(&predicate, vec![root_value(e, literal)])
            .and_then(|v| ctx.truthy(&v));
        r.map_err(|e| {
            *failure.borrow_mut() = Some(e);
            Error::Unsupported("roots predicate failed".into())
        })
    };
    let pred: Option<&mut bela_polytools::roots::RootPredicate<'_>> = if predicate.is_none() {
        None
    } else {
        Some(&mut call)
    };
    let r = core.roots_finish(raw, filter.as_deref(), pred, strict);
    if let Some(e) = failure.borrow_mut().take() {
        return Err(e);
    }
    let r = r?;
    if multiple {
        return Ok(Value::List(
            core.roots_multiple(&r.roots)
                .iter()
                .map(|e| root_value(e, r.is_literal(e)))
                .collect(),
        ));
    }
    Ok(Value::Dict(
        r.roots
            .iter()
            .map(|(e, k)| (root_value(e, r.is_literal(e)), Value::int(*k as i64)))
            .collect(),
    ))
}
