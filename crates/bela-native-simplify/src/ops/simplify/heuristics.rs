//! `simplify`, `powsimp` and `nsimplify` (`sympy.simplify.simplify`,
//! `sympy.simplify.powsimp`).
//!
//! `simplify`'s `measure` is a callback: the engine calls it (and, for
//! `measure=None`, compares choices with the host's `<`) while it
//! simplifies, through hooks installed for the duration of the call.

use std::cell::RefCell;
use std::rc::Rc;

use bela_core::{Compound, Error, Expr, Node, Special};

use super::{expr, is_basic};
use crate::bind::Args;
use crate::context::{Ctx, SympifyOptions};
use crate::error::{NativeError, Result};
use crate::op::{Lit, Op, Ty, opt, pos, varkw};
use crate::value::Value;

pub static SIMPLIFY: Op = Op::function(
    "simplify",
    "sympy.simplify.simplify.simplify",
    &[
        pos("expr", Ty::Expr),
        opt("ratio", Ty::Any, Lit::Float(1.7)),
        opt("measure", Ty::Callable, Lit::Name("count_ops")),
        opt("rational", Ty::Any, Lit::Bool(false)),
        opt("inverse", Ty::Truthy, Lit::Bool(false)),
        opt("doit", Ty::Truthy, Lit::Bool(true)),
        varkw("kwargs"),
    ],
    Ty::Expr,
    simplify,
);

pub static POWSIMP: Op = Op::function(
    "powsimp",
    "sympy.simplify.powsimp.powsimp",
    &[
        pos("expr", Ty::Expr),
        opt("deep", Ty::Truthy, Lit::Bool(false)),
        opt("combine", Ty::Str, Lit::Str("all")),
        opt("force", Ty::Truthy, Lit::Bool(false)),
        opt("measure", Ty::Callable, Lit::Name("count_ops")),
    ],
    Ty::Expr,
    powsimp,
);

pub static NSIMPLIFY: Op = Op::function(
    "nsimplify",
    "sympy.simplify.simplify.nsimplify",
    NSIMPLIFY_PARAMS,
    Ty::Expr,
    nsimplify,
);

const NSIMPLIFY_PARAMS: &[crate::op::Param] = &[
    pos("expr", Ty::Expr),
    opt("constants", Ty::Any, Lit::EmptyTuple),
    opt("tolerance", Ty::Any, Lit::None),
    opt("full", Ty::Truthy, Lit::Bool(false)),
    opt("rational", Ty::Any, Lit::None),
    opt("rational_conversion", Ty::Str, Lit::Str("base10")),
];

pub use crate::call_hooks::with_units;
use crate::call_hooks::{HostRef, Stash, stash};

/// Whether `v` is `oo` (`S.Infinity`, or a float infinity).
fn is_infinite(ctx: &Ctx<'_>, v: &Value) -> Result<bool> {
    Ok(match v {
        Value::Expr(e) => matches!(e.node(), Node::Special(Special::Infinity)),
        Value::Float(x) => *x == f64::INFINITY,
        Value::Foreign(_) if ctx.host.type_name(v) == "float" => {
            ctx.host.float(v)? == f64::INFINITY
        }
        _ => false,
    })
}

/// The interval reducer only expands a tangent inequality on a single
/// period. In an unbounded Piecewise condition that is not an equivalent
/// truth set. Preserve the source expression rather than guessing a domain.
pub(in crate::ops) fn has_periodic_piecewise_guard(e: &Expr) -> bool {
    use bela_core::traverse::has_where;
    has_where(e, |node| {
        let Node::Func(bela_core::Func::Piecewise, pairs) = node.node() else {
            return false;
        };
        pairs.iter().any(|pair| {
            pair.args().get(1).is_some_and(|condition| {
                has_where(condition, |comparison| {
                    matches!(
                        comparison.node(),
                        Node::Compound(
                            Compound::LessThan
                                | Compound::StrictLessThan
                                | Compound::GreaterThan
                                | Compound::StrictGreaterThan,
                            _
                        )
                    ) && has_where(comparison, |arg| {
                        matches!(arg.node(), Node::Func(bela_core::Func::Tan, _))
                    })
                })
            })
        })
    })
}

/// `simplify(expr, ratio=1.7, measure=count_ops, rational=False,
/// inverse=False, doit=True, **kwargs)`.
fn simplify(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    if !a.varkw.is_empty()
        && let Some(result) = super::super::full_simplify::opt_in(ctx, a)
    {
        return result;
    }
    simplify_dialect(ctx, a, None)
}

/// `simplify` without `bela=`, or with the search of at most `effort` nodes
/// that `{"effort": "max"}` adds.
pub(in crate::ops) fn simplify_dialect(
    ctx: &Ctx<'_>,
    a: &Args,
    effort: Option<usize>,
) -> Result<Value> {
    let measure = a
        .given(2)
        .filter(|m| !ctx.host.is_builtin(m, "count_ops"))
        .cloned();
    let ratio = a.given(1).cloned().unwrap_or(Value::Float(1.7));
    let rational = a.value(3);
    let inverse = a.value(4);
    let doit = a.value(5);
    simplify_with(
        ctx,
        &a.value(0),
        &ratio,
        measure,
        &rational,
        &inverse,
        &doit,
        effort,
    )
}

/// `simplify` for the engine: its own steps with the default options.
pub(in crate::ops) fn simplify_default(ctx: &Ctx<'_>, expr: &Value) -> Result<Value> {
    bela_core::ext::simplify::for_engine(|| {
        simplify_with(
            ctx,
            expr,
            &Value::Float(1.7),
            None,
            &Value::Bool(false),
            &Value::Bool(false),
            &Value::Bool(true),
            None,
        )
    })
}

/// `simplify` with its options as values (`measure` None: the default).
#[allow(clippy::too_many_arguments)] // SymPy's options, one for one
fn simplify_with(
    ctx: &Ctx<'_>,
    v: &Value,
    ratio: &Value,
    measure: Option<Value>,
    rational: &Value,
    inverse: &Value,
    doit: &Value,
    effort: Option<usize>,
) -> Result<Value> {
    let c = ctx.core;
    // `sympify(expr, rational=rational)`: a string's floats parse as
    // Rationals.
    let e = match v {
        Value::Expr(_) => v.clone(),
        v => {
            let opts = SympifyOptions {
                rational: ctx.truthy(rational)?,
                ..SympifyOptions::default()
            };
            ctx.host.sympify_with(c, v, &opts)?
        }
    };
    let opts = || {
        vec![
            ("ratio".to_string(), ratio.clone()),
            ("rational".to_string(), rational.clone()),
            ("inverse".to_string(), inverse.clone()),
            ("doit".to_string(), doit.clone()),
        ]
    };
    let with_measure = || {
        let mut o = opts();
        o.push((
            "measure".to_string(),
            measure.clone().unwrap_or(Value::Builtin("count_ops")),
        ));
        o
    };
    if crate::owner::boolean_host(ctx.host, "matrix.call.is_explicit_matrix", &e)
        && !ctx.host.flag(&e, "is_MatrixExpr")
    {
        // MatrixBase._eval_simplify: each entry with the options.
        let mut m = crate::owner::data_host::<bela_core::matrix_data::Matrix, _>(
            ctx.core,
            ctx.host,
            "matrix.data",
            &e,
        )?;
        if effort.is_none()
            && !m.data.iter().any(has_periodic_piecewise_guard)
            && let Some(data) =
                crate::par::simplify_entries(ctx, &m.data, ratio, rational, inverse, doit)?
        {
            m.data = data;
            return crate::owner::query_host(
                c,
                ctx.host,
                "matrix.call.matrix_like",
                &e,
                &[crate::owner::snapshot("matrix.storage-read", m)],
            );
        }
        for x in &mut m.data {
            let x_ = expr(x.clone());
            let r = simplify_with(ctx, &x_, ratio, None, rational, inverse, doit, effort)?;
            *x = ctx.convert(&r)?;
        }
        return crate::owner::query_host(
            c,
            ctx.host,
            "matrix.call.matrix_like",
            &e,
            &[crate::owner::snapshot("matrix.storage-read", m)],
        );
    }
    if !is_basic(&e) {
        return Ok(e);
    }
    let x = ctx.convert(&e)?;
    if crate::registry::extensions().iter().any(|bundle| {
        bundle
            .simplify_receivers
            .iter()
            .any(|head| matches!(x.node(), Node::Compound(kind, _) if kind == head))
    }) {
        return ctx
            .host
            .call_method(&e, "_eval_simplify", vec![], with_measure());
    }
    if ctx.host.flag(&e, "is_MatrixExpr") {
        return ctx.host.call_method(&e, "_eval_simplify", vec![], opts());
    }
    if let Node::Opaque(class, _) = x.node()
        && class.name() == "AlgebraicNumber"
    {
        let m = measure.clone().unwrap_or(Value::Builtin("count_ops"));
        return ctx.host.call_function(
            "sympy_bela._sympy_bela.simplify",
            "_algebraic_number_simplify",
            vec![e, m, ratio.clone()],
            vec![],
        );
    }
    if ctx.host.defines(&e, "_eval_simplify") {
        // A user class simplifies itself.
        return ctx
            .host
            .call_method(&e, "_eval_simplify", vec![], with_measure());
    }
    let infinite = is_infinite(ctx, ratio)?;
    // A ratio that can't multiply the measure (`ratio=None`) fails only
    // where SymPy's simplify reaches `ratio*measure(original_expr)`.
    let ratio_error = if infinite {
        None
    } else {
        ctx.host.binary_type_error("*", ratio, &Value::int(1))?
    };
    let ratio = if infinite {
        None
    } else if ratio_error.is_some() {
        Some(f64::NAN)
    } else {
        Some(ctx.host.float(ratio)?)
    };
    let rational = match rational {
        Value::None => None,
        r => Some(ctx.truthy(r)?),
    };
    let opts = bela_core::build_simplify::SimplifyOpts {
        ratio,
        inverse: ctx.truthy(inverse)?,
        doit: ctx.truthy(doit)?,
        rational,
        wider: bela_core::ext::simplify::for_user(),
    };
    if has_periodic_piecewise_guard(&x) {
        return Ok(expr(x));
    }
    let host = HostRef::new(ctx.host);
    let errors: Stash = Rc::new(RefCell::new(None));
    let call = || -> Result<Expr> {
        let run = || {
            bela_simplify::settings::with_ratio_error(ratio_error.clone(), || {
                let plain = c.simplify(&x, opts)?;
                match effort {
                    Some(nodes) => {
                        let source = if opts.doit { c.doit(&x)? } else { x.clone() };
                        bela_fullsimplify::effort::shortest(&source, &plain, nodes, &|e| {
                            c.simplify(e, opts)
                        })
                    }
                    None => Ok(plain),
                }
            })
        };
        if !ctx.host.has_units() {
            return Ok(run()?);
        }
        let errs = errors.clone();
        let units = Rc::new(move |e: &Expr| -> Expr {
            host.get().units_simplify(e).unwrap_or_else(|err| {
                stash(&errs, err);
                e.clone()
            })
        });
        Ok(bela_simplify::settings::with_quantity_simplifier(
            units, run,
        )?)
    };
    let r = match measure {
        None => call(),
        Some(m) => {
            let pure = ctx.host.has_attr(&m, bela_core::pure::MARKER)
                && matches!(
                    ctx.host.get_attr(&m, bela_core::pure::MARKER)?,
                    Value::Bool(true)
                );
            let measure_is_none = m.is_none();
            let errs = errors.clone();
            let f = Rc::new(move |e: &Expr| -> f64 {
                let h = host.get();
                let r = h
                    .call(&m, vec![Value::Expr(e.clone())])
                    .and_then(|v| h.float(&v));
                r.unwrap_or_else(|err| {
                    stash(&errs, err);
                    0.0
                })
            });
            if measure_is_none {
                // `min(choices, key=None)` compares the choices themselves.
                let errs = errors.clone();
                let less = Rc::new(move |a: &Expr, b: &Expr| -> bool {
                    host.get().lt(a, b).unwrap_or_else(|err| {
                        stash(&errs, err);
                        false
                    })
                });
                bela_simplify::settings::with_keyless_shorter(less, || {
                    bela_simplify::settings::with_simplify_measure(f, call)
                })
            } else if pure {
                bela_simplify::settings::with_pure_simplify_measure(f, call)
            } else {
                bela_simplify::settings::with_simplify_measure(f, call)
            }
        }
    };
    if let Some(err) = errors.borrow_mut().take() {
        return Err(err);
    }
    Ok(expr(r?))
}

/// `powsimp(expr, deep=False, combine='all', force=False,
/// measure=count_ops)`: only SymPy's default measure (or None).
fn powsimp(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    if let Some(m) = a.given(4)
        && !m.is_none()
        && !ctx.host.is_builtin(m, "count_ops")
    {
        return Err(NativeError::Core(Error::Unsupported(
            "powsimp with a custom measure".into(),
        )));
    }
    let e = ctx.sympify(&a.value(0))?;
    if !is_basic(&e) {
        return Ok(e);
    }
    let e = ctx.convert(&e)?;
    let deep = a.truthy(ctx, 1)?;
    let combine = match a.given(2) {
        Some(c) => ctx.string(c, "combine")?,
        None => "all".into(),
    };
    let force = a.truthy(ctx, 3)?;
    use bela_core::build::power_options::Combine;
    let combine = match combine.as_str() {
        "all" => Combine::All,
        "exp" => Combine::Exp,
        "base" => Combine::Base,
        // SymPy checks `combine` only when it reaches a product (a power
        // is simplified as `expr*_y`): atoms, and functions and sums
        // without one, come back unchanged.
        _ if !reaches_product(&e, deep) => return Ok(Value::Expr(e)),
        _ => {
            return Err(NativeError::Core(Error::InvalidArgument(
                "combine must be one of ('all', 'exp', 'base').".into(),
            )));
        }
    };
    Ok(expr(ctx.core.powsimp(&e, deep, combine, force)))
}

/// Whether `powsimp(e, deep)` reaches its handling of a product, which
/// reads `combine`.
fn reaches_product(e: &Expr, deep: bool) -> bool {
    if e.args().is_empty() || bela_matrices::is_matrix(e) {
        return false;
    }
    match e.node() {
        Node::Mul(_) | Node::Pow(_) => true,
        Node::Add(_) => e.args().iter().any(|a| reaches_product(a, deep)),
        _ => deep && e.args().iter().any(|a| reaches_product(a, deep)),
    }
}

/// `powsimp(expr, *args, **kwargs)` (`Expr.powsimp`).
pub fn powsimp_call(
    ctx: &Ctx<'_>,
    mut positional: Vec<Value>,
    kwargs: Vec<(String, Value)>,
    e: Value,
) -> Result<Value> {
    positional.insert(0, e);
    let args = crate::bind::bind(&POWSIMP, positional, kwargs)?;
    powsimp(ctx, &args)
}

/// The items of `constants` (any iterable).
fn constant_items(ctx: &Ctx<'_>, v: &Value) -> Result<Vec<Value>> {
    match v {
        Value::List(xs) | Value::Tuple(xs) => Ok(xs.clone()),
        Value::Expr(e) if matches!(e.node(), Node::Compound(Compound::Tuple, _)) => {
            Ok(e.args().iter().cloned().map(Value::Expr).collect())
        }
        v => ctx.host.iter_items(v, false)?.ok_or_else(|| {
            NativeError::Core(Error::Type(format!(
                "'{}' object is not iterable",
                ctx.host.type_name(v)
            )))
        }),
    }
}

fn nsimplify(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    nsimplify_values(
        ctx,
        &a.value(0),
        a.given(1),
        &a.value(2),
        &a.value(3),
        &a.value(4),
        a.given(5),
    )
}

/// `nsimplify(expr, constants=(), tolerance=None, full=False,
/// rational=None, rational_conversion='base10')`.
pub fn nsimplify_values(
    ctx: &Ctx<'_>,
    v: &Value,
    constants: Option<&Value>,
    tolerance: &Value,
    full: &Value,
    rational: &Value,
    conversion: Option<&Value>,
) -> Result<Value> {
    if let Value::Int(i) = v {
        return Ok(expr(ctx.core.integer(i.clone())));
    }
    let conversion = match conversion {
        Some(c) => ctx.string(c, "rational_conversion")?,
        None => "base10".into(),
    };
    if conversion != "base10" && conversion != "exact" {
        return Err(NativeError::Core(Error::Unsupported(format!(
            "rational_conversion='{conversion}'"
        ))));
    }
    let e = ctx.sympify_expr(v)?;
    let constants = match constants {
        Some(c) => constant_items(ctx, c)?
            .iter()
            .map(|c| ctx.sympify_expr(c))
            .collect::<Result<Vec<_>>>()?,
        None => vec![],
    };
    let tolerance = match tolerance {
        Value::None => None,
        Value::Int(i) => Some(i.to_f64()),
        Value::Float(x) => Some(*x),
        t if ctx.host.type_name(t) == "float" => Some(ctx.host.float(t)?),
        _ => {
            return Err(NativeError::Core(Error::Unsupported(
                "nsimplify with a tolerance that is not a Python number".into(),
            )));
        }
    };
    let rational = match rational {
        Value::None => None,
        r => Some(ctx.truthy(r)?),
    };
    let opts = bela_core::build::simplification_options::NsimplifyOpts {
        constants,
        tolerance,
        full: ctx.truthy(full)?,
        rational,
        exact: conversion == "exact",
    };
    let c = ctx.core;
    Ok(expr(c.nsimplify(&e, &opts)?))
}

bela_native_base::independent_call!(
    SIMPLIFY_MANY,
    "simplify_many",
    SIMPLIFY,
    Some(16),
    simplify_request,
    "simplify",
    ">>> from sympy_bela import simplify_many\n\
     >>> from sympy_bela.sympy import cos, sin, symbols\n\
     >>> x = symbols(\"x\")\n\
     >>> simplify_many([sin(x)**2 + cos(x)**2, (x**2 - 1)/(x - 1)])\n\
     [1, x + 1]\n"
);
crate::register_ops! { SIMPLIFY_MANY }

fn simplify_request(ctx: &Ctx<'_>, a: &Args) -> bool {
    use bela_native_base::independent_calls::scalar_tree;
    let Some(v @ Value::Expr(e)) = a.given(0) else {
        return false;
    };
    a.varkw.is_empty()
        && a.given(1)
            .is_none_or(|v| matches!(v, Value::Int(_) | Value::Float(_)))
        && a.given(2).is_none()
        && (3..=5).all(|i| {
            a.given(i)
                .is_none_or(|v| matches!(v, Value::Bool(_) | Value::None))
        })
        && scalar_tree(e, &[])
        && !ctx.host.defines(v, "_eval_simplify")
}
