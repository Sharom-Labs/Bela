//! `sympy.polys.partfrac`: `apart` (threaded over matrices and sequences,
//! as SymPy's `@xthreaded`), `apart_list`, `assemble_partfrac_list`,
//! `apart_undetermined_coeffs`, `apart_full_decomposition`, and
//! `Expr.apart`.
#[allow(unused_imports)]
use crate::ValueExt as _;
#[allow(unused_imports)]
use crate::{CtxPolysExt as _, HostPolysExt as _, ValueExt as _};
use bela_polytools::prelude::PartfracFullContext as _;
use bela_polytools::prelude::PartfracUndeterminedContext as _;
#[allow(unused_imports)]
use bela_polytools::prelude::*;

use bela_core::Error;
use bela_core::Expr;
use bela_polytools::options::PolyOpts;
use bela_polytools::partfrac::full::PartfracList;
use bela_polytools::partfrac::full::PartfracRoots;
use bela_polytools::partfrac::full::PartfracTerm;
use bela_polytools::poly::Poly;

use super::options::{Options, allowed_flags};
use crate::bind::Args;
use crate::context::{Ctx, Items};
use crate::error::{NativeError, Result};
use crate::op::{Lit, Op, Ty, opt, pos, varkw};
use crate::value::Value;

pub static APART: Op = Op::function(
    "apart",
    "sympy.polys.partfrac.apart",
    &[
        pos("f", Ty::Any),
        opt("x", Ty::Expr, Lit::None),
        opt("full", Ty::Truthy, Lit::Bool(false)),
        varkw("options"),
    ],
    Ty::Any,
    apart,
);
pub static EXPR_APART: Op = Op::method(
    "Expr.apart",
    "sympy.core.expr.Expr.apart",
    "Expr",
    &[
        pos("self", Ty::Basic),
        opt("x", Ty::Expr, Lit::None),
        varkw("args"),
    ],
    Ty::Any,
    expr_apart,
);
pub static APART_LIST: Op = Op::function(
    "apart_list",
    "sympy.polys.partfrac.apart_list",
    &[
        pos("f", Ty::Expr),
        opt("x", Ty::Expr, Lit::None),
        opt("dummies", Ty::Any, Lit::None),
        varkw("options"),
    ],
    Ty::Any,
    apart_list,
);
pub static ASSEMBLE_PARTFRAC_LIST: Op = Op::function(
    "assemble_partfrac_list",
    "sympy.polys.partfrac.assemble_partfrac_list",
    &[pos("partial_list", Ty::Any)],
    Ty::Expr,
    assemble_partfrac_list,
);
pub static APART_UNDETERMINED_COEFFS: Op = Op::function(
    "apart_undetermined_coeffs",
    "sympy.polys.partfrac.apart_undetermined_coeffs",
    &[pos("P", Ty::Any), pos("Q", Ty::Any)],
    Ty::Expr,
    apart_undetermined_coeffs,
);
pub static APART_FULL_DECOMPOSITION: Op = Op::function(
    "apart_full_decomposition",
    "sympy.polys.partfrac.apart_full_decomposition",
    &[pos("P", Ty::Any), pos("Q", Ty::Any)],
    Ty::Expr,
    apart_full_decomposition,
);

/// The options that keep `set_defaults(options, extension=True)` from
/// applying (`extension` itself and those excluding it).
const NO_EXTENSION_DEFAULT: [&str; 8] = [
    "extension",
    "greedy",
    "composite",
    "domain",
    "split",
    "gaussian",
    "modulus",
    "symmetric",
];

/// `allowed_flags(options, [])`, `set_defaults(options, extension=True)`
/// and the options built.
fn apart_opts(ctx: &Ctx<'_>, options: &[(String, Value)]) -> Result<PolyOpts> {
    let mut args = options.to_vec();
    if !args
        .iter()
        .any(|(k, _)| NO_EXTENSION_DEFAULT.contains(&k.as_str()))
    {
        args.push(("extension".into(), Value::Bool(true)));
    }
    if !options.is_empty() {
        allowed_flags(options, &[])?;
    }
    Ok(Options::build(ctx, &[], &args)?.poly_opts())
}

fn apart_value(
    ctx: &Ctx<'_>,
    f: &Value,
    x: &Value,
    full: bool,
    options: &[(String, Value)],
) -> Result<Value> {
    if crate::owner::boolean_host(ctx.host, "matrix.is-base", f) {
        let m = crate::owner::data::<bela_core::matrix_data::Matrix>(ctx, "matrix.data", f)?;
        let data = m
            .data
            .iter()
            .map(|e| {
                let r = apart_value(ctx, &Value::Expr(e.clone()), x, full, options)?;
                ctx.convert(&r)
            })
            .collect::<Result<Vec<_>>>()?;
        let r = bela_core::matrix_data::Matrix::new(m.rows, m.cols, data);
        return crate::owner::query_host(
            ctx.core,
            ctx.host,
            "matrix.call.matrix_like",
            f,
            &[crate::owner::snapshot("matrix.storage-read", r)],
        );
    }
    match f {
        Value::List(xs) => {
            return Ok(Value::List(
                xs.iter()
                    .map(|g| apart_value(ctx, g, x, full, options))
                    .collect::<Result<_>>()?,
            ));
        }
        Value::Tuple(xs) => {
            return Ok(Value::Tuple(
                xs.iter()
                    .map(|g| apart_value(ctx, g, x, full, options))
                    .collect::<Result<_>>()?,
            ));
        }
        Value::Foreign(_) => {
            if let Some(Items::Set(xs)) = ctx.host.items(f)? {
                let items = xs
                    .iter()
                    .map(|g| apart_value(ctx, g, x, full, options))
                    .collect::<Result<Vec<_>>>()?;
                let set = ctx.host.get_method(f, "__class__")?;
                return ctx.host.call(&set, vec![Value::List(items)]);
            }
        }
        _ => {}
    }
    let e = ctx.sympify_expr(f)?;
    let opts = apart_opts(ctx, options)?;
    let x = if x.is_none() {
        None
    } else {
        Some(ctx.sympify_expr(x)?)
    };
    let core = ctx.core;
    Ok(Value::Expr(ctx.detached(|| {
        core.apart_opts(&e, x.as_ref(), full, &opts)
    })?))
}

/// `apart(f, x=None, full=False, **options)`.
fn apart(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let full = a.truthy(ctx, 2)?;
    apart_value(ctx, &a.value(0), &a.value(1), full, &a.varkw)
}

/// `Expr.apart(x=None, **args)`: `apart(self, x, **args)`.
fn expr_apart(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let mut full = false;
    let mut options = vec![];
    for (k, v) in &a.varkw {
        if k == "full" {
            full = ctx.truthy(v)?;
        } else {
            options.push((k.clone(), v.clone()));
        }
    }
    apart_value(ctx, &a.value(0), &a.value(1), full, &options)
}

fn poly_arg(ctx: &Ctx<'_>, v: &Value) -> Result<Poly> {
    match ctx.poly_of(v)? {
        Some((p, _)) => Ok(p),
        None => Err(NativeError::Core(Error::Attribute(format!(
            "'{}' object has no attribute 'rep'",
            ctx.host.type_name(v)
        )))),
    }
}

fn terms_value(terms: Vec<PartfracTerm>) -> Value {
    Value::List(
        terms
            .into_iter()
            .map(|t| {
                let r = match t.roots {
                    PartfracRoots::Poly(p) => Value::poly(p, false),
                    PartfracRoots::Roots(rs) => {
                        Value::List(rs.into_iter().map(Value::Expr).collect())
                    }
                };
                let ex = match t.exponent.as_number().and_then(|n| n.as_integer()) {
                    Some(i) => match i.to_i64() {
                        Some(v) => Value::int(v),
                        None => Value::Expr(t.exponent),
                    },
                    None => Value::Expr(t.exponent),
                };
                Value::Tuple(vec![r, Value::Expr(t.numer), Value::Expr(t.denom), ex])
            })
            .collect(),
    )
}

/// `apart_list(f, x=None, dummies=None, **options)`: `dummies` is read
/// lazily (`next(dummies)`), else the same `Dummy('w')` each time.
fn apart_list(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let e = a.expr(ctx, 0)?;
    let opts = apart_opts(ctx, &a.varkw)?;
    let x = a.opt_expr(ctx, 1)?;
    let dummies = a.value(2);
    let core = ctx.core;
    let mut err: Option<NativeError> = None;
    let r = if dummies.is_none() {
        let w = core.dummy(Some("w"), &[], None)?;
        let mut next = || Ok(w.clone());
        core.apart_list(&e, x.as_ref(), &mut next, &opts)
    } else if let Value::Iter(it) = &dummies {
        // A native iterator (a by-name caller's sequence of dummies).
        let mut next = || -> bela_core::Result<Expr> {
            let r = (|| -> Result<Expr> {
                let mut step = it
                    .lock()
                    .map_err(|_| NativeError::Core(Error::Runtime("iterator poisoned".into())))?;
                match (*step)()? {
                    Some(v) => ctx.convert(&v),
                    None => Err(NativeError::Core(Error::Runtime("StopIteration".into()))),
                }
            })();
            r.map_err(|e| {
                err = Some(e);
                Error::Runtime("dummies failed".into())
            })
        };
        core.apart_list(&e, x.as_ref(), &mut next, &opts)
    } else {
        let step = ctx.host.get_method(&dummies, "__next__")?;
        let mut next = || -> bela_core::Result<Expr> {
            let r = (|| -> Result<Expr> {
                let v = ctx.host.call_kw(&step, vec![], vec![])?;
                ctx.convert(&v)
            })();
            r.map_err(|e| {
                err = Some(e);
                Error::Runtime("dummies failed".into())
            })
        };
        core.apart_list(&e, x.as_ref(), &mut next, &opts)
    };
    if let Some(e) = err {
        return Err(e);
    }
    Ok(match r? {
        PartfracList::Atom(a) => Value::Expr(a),
        PartfracList::List(common, poly, terms) => Value::Tuple(vec![
            Value::Expr(common),
            Value::poly(poly, false),
            terms_value(terms),
        ]),
    })
}

/// The items of a sequence argument (`partial_list[i]`).
fn seq(ctx: &Ctx<'_>, v: &Value) -> Result<Vec<Value>> {
    match v {
        Value::List(xs) | Value::Tuple(xs) => Ok(xs.clone()),
        v => Ok(ctx.host.iter_items(v, true)?.unwrap_or_default()),
    }
}

/// `assemble_partfrac_list(partial_list)`.
fn assemble_partfrac_list(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let pl = seq(ctx, &a.value(0))?;
    let get = |i: usize| -> Result<Value> {
        pl.get(i)
            .cloned()
            .ok_or_else(|| NativeError::Core(Error::Index("tuple index out of range".into())))
    };
    let common = ctx.sympify_expr(&get(0)?)?;
    let polypart = poly_arg(ctx, &get(1)?)?;
    let mut terms = vec![];
    for t in seq(ctx, &get(2)?)? {
        let t = seq(ctx, &t)?;
        let item = |i: usize| -> Result<Value> {
            t.get(i)
                .cloned()
                .ok_or_else(|| NativeError::Core(Error::Index("tuple index out of range".into())))
        };
        let r = item(0)?;
        let roots = match ctx.poly_of(&r)? {
            Some((p, _)) => PartfracRoots::Poly(p),
            None => PartfracRoots::Roots(
                seq(ctx, &r)?
                    .iter()
                    .map(|x| ctx.sympify_expr(x))
                    .collect::<Result<_>>()?,
            ),
        };
        terms.push(PartfracTerm {
            roots,
            numer: ctx.sympify_expr(&item(1)?)?,
            denom: ctx.sympify_expr(&item(2)?)?,
            exponent: ctx.sympify_expr(&item(3)?)?,
        });
    }
    let list = PartfracList::List(common, polypart, terms);
    let core = ctx.core;
    Ok(Value::Expr(
        ctx.detached(|| core.assemble_partfrac_list(&list))?,
    ))
}

/// `apart_undetermined_coeffs(P, Q)` of univariate polys.
fn apart_undetermined_coeffs(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let (p, q) = (poly_arg(ctx, &a.value(0))?, poly_arg(ctx, &a.value(1))?);
    let core = ctx.core;
    Ok(Value::Expr(
        ctx.detached(|| core.apart_undetermined_coeffs(&p, &q))?,
    ))
}

/// `apart_full_decomposition(P, Q)`.
fn apart_full_decomposition(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let (p, q) = (poly_arg(ctx, &a.value(0))?, poly_arg(ctx, &a.value(1))?);
    let core = ctx.core;
    Ok(Value::Expr(
        ctx.detached(|| core.apart_full_decomposition(&p, &q))?,
    ))
}
