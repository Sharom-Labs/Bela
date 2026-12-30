//! `sympy.simplify.cse_main`: `cse` with SymPy's arguments (matrices,
//! `symbols`, `optimizations`, `postprocess`, `order`, `ignore`, `list`)
//! over the engine's `opt_cse` and `tree_cse` (`bela_codegen::cse`), and
//! the postprocessing idioms (`reps_toposort`, `cse_separate`,
//! `cse_release_variables`, `preprocess_for_cse`, `postprocess_for_cse`).
//!
//! The host is asked only for what its runtime defines: iterating the
//! inputs and `symbols` (drawn lazily: SymPy's `numbered_symbols` is
//! endless), calling the optimizations and `postprocess`, and the classes
//! of its matrices.

#[allow(unused_imports)]
use bela_native_polys::{CtxPolysExt as _, HostPolysExt as _, ValueExt as _};

use bela_codegen::cse::{CseOptions, cse_with, postprocess, remembered};
use bela_core::matrix_data::Matrix;
use bela_core::{Error, Expr};

use crate::bind::Args;
use crate::context::{Ctx, Items};
use crate::error::{NativeError, Result};
use crate::op::{Lit, Op, Ty, opt, pos};
use crate::value::Value;

pub static CSE: Op = Op::function(
    "cse",
    "sympy.simplify.cse_main.cse",
    &[
        pos("exprs", Ty::Any),
        opt("symbols", Ty::Any, Lit::None),
        opt("optimizations", Ty::Any, Lit::None),
        opt("postprocess", Ty::Callable, Lit::None),
        opt("order", Ty::Any, Lit::Str("canonical")),
        opt("ignore", Ty::Any, Lit::EmptyTuple),
        opt("list", Ty::Truthy, Lit::Bool(true)),
    ],
    Ty::Any,
    cse,
);

pub static PREPROCESS_FOR_CSE: Op = Op::function(
    "preprocess_for_cse",
    "sympy.simplify.cse_main.preprocess_for_cse",
    &[pos("expr", Ty::Any), pos("optimizations", Ty::Any)],
    Ty::Any,
    preprocess_kernel,
);

pub static POSTPROCESS_FOR_CSE: Op = Op::function(
    "postprocess_for_cse",
    "sympy.simplify.cse_main.postprocess_for_cse",
    &[pos("expr", Ty::Any), pos("optimizations", Ty::Any)],
    Ty::Any,
    postprocess_kernel,
);

pub static REPS_TOPOSORT: Op = Op::function(
    "reps_toposort",
    "sympy.simplify.cse_main.reps_toposort",
    &[pos("r", Ty::Any)],
    Ty::Any,
    reps_toposort,
);

pub static CSE_SEPARATE: Op = Op::function(
    "cse_separate",
    "sympy.simplify.cse_main.cse_separate",
    &[pos("r", Ty::Any), pos("e", Ty::Any)],
    Ty::Any,
    cse_separate,
);

pub static CSE_RELEASE_VARIABLES: Op = Op::function(
    "cse_release_variables",
    "sympy.simplify.cse_main.cse_release_variables",
    &[pos("r", Ty::Any), pos("e", Ty::Any)],
    Ty::Any,
    cse_release_variables,
);

/// One `(pre, post)` pair of `optimizations`.
enum Step {
    /// Host callables (either may be None).
    Host(Value, Value),
    /// `basic_optimizations`' `(sub_pre, sub_post)`.
    Sub,
    /// `basic_optimizations`' `(factor_terms, None)`.
    FactorTerms,
}

fn type_error(m: String) -> NativeError {
    NativeError::Core(Error::Type(m))
}

/// The items of an iterable (`for x in v`), or its `TypeError`.
fn iterate(ctx: &Ctx<'_>, v: &Value) -> Result<Vec<Value>> {
    if let Value::List(xs) | Value::Tuple(xs) | Value::Set(xs) = v {
        return Ok(xs.clone());
    }
    if let Some(s) = ctx.string_value(v) {
        return Ok(s.chars().map(|c| Value::str(&c.to_string())).collect());
    }
    match ctx.host.iter_items(v, false)? {
        Some(xs) => Ok(xs),
        None => Err(type_error(format!(
            "'{}' object is not iterable",
            ctx.host.type_name(v)
        ))),
    }
}

/// `optimizations`: None, `'basic'`, or `(pre, post)` pairs.
fn steps(ctx: &Ctx<'_>, v: &Value, basic: bool) -> Result<Vec<Step>> {
    if v.is_none() {
        return Ok(vec![]);
    }
    if basic && ctx.string_value(v).as_deref() == Some("basic") {
        return Ok(vec![Step::Sub, Step::FactorTerms]);
    }
    let mut out = vec![];
    for pair in iterate(ctx, v)? {
        let items = iterate(ctx, &pair)?;
        let [pre, post] = <[Value; 2]>::try_from(items).map_err(|xs| {
            NativeError::Core(Error::InvalidArgument(if xs.len() > 2 {
                "too many values to unpack (expected 2)".to_string()
            } else {
                format!("not enough values to unpack (expected 2, got {})", xs.len())
            }))
        })?;
        out.push(Step::Host(pre, post));
    }
    Ok(out)
}

fn factor_terms(ctx: &Ctx<'_>, e: Value) -> Result<Value> {
    let op = &crate::ops::exprtools::FACTOR_TERMS;
    let args = crate::bind::bind(op, vec![e], Vec::<(&str, Value)>::new())?;
    op.run(ctx, &args)
}

/// `preprocess_for_cse(expr, optimizations)`.
fn preprocess(ctx: &Ctx<'_>, mut e: Value, steps: &[Step]) -> Result<Value> {
    for s in steps {
        e = match s {
            Step::Host(pre, _) if pre.is_none() => e,
            Step::Host(pre, _) => ctx.call_value(pre, vec![e])?,
            Step::Sub => Value::Expr(ctx.core.sub_pre_pub(&ctx.basic(&e)?)?),
            Step::FactorTerms => factor_terms(ctx, e)?,
        };
    }
    Ok(e)
}

/// `postprocess_for_cse(expr, optimizations)`: the postprocessors in
/// reverse order.
fn postprocess_(ctx: &Ctx<'_>, mut e: Value, steps: &[Step]) -> Result<Value> {
    for s in steps.iter().rev() {
        e = match s {
            Step::Host(_, post) if post.is_none() => e,
            Step::Host(_, post) => ctx.call_value(post, vec![e])?,
            Step::Sub => Value::Expr(ctx.core.sub_post_pub(&ctx.basic(&e)?)?),
            Step::FactorTerms => e,
        };
    }
    Ok(e)
}

fn preprocess_kernel(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let steps = steps(ctx, &a.value(1), false)?;
    preprocess(ctx, a.value(0), &steps)
}

fn postprocess_kernel(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let steps = steps(ctx, &a.value(1), false)?;
    postprocess_(ctx, a.value(0), &steps)
}

/// How an input of `cse` is given back.
enum Kind {
    Plain,
    /// A dense matrix: its shape and whether it is immutable.
    Dense(usize, usize, bool),
    /// A sparse matrix: the input (its class for an immutable one).
    Sparse(Value, usize, usize, bool),
}

fn tuple(ctx: &Ctx<'_>, items: Vec<Expr>) -> Result<Value> {
    Ok(Value::Expr(ctx.core.tuple(&items)?))
}

/// The input `e` as `cse` hands it on (a matrix as the `Tuple` of its
/// entries, or of its `((i, j), v)` items), and how it comes back.
fn flatten(ctx: &Ctx<'_>, e: Value) -> Result<(Value, Kind)> {
    // `isinstance(e, (Matrix, ImmutableMatrix, SparseMatrix,
    // ImmutableSparseMatrix))`: explicit matrices only (a `MatrixExpr` is
    // an expression).
    let explicit = match &e {
        Value::Expr(x) => matches!(
            bela_core::order::class_name(x),
            "ImmutableDenseMatrix" | "ImmutableSparseMatrix"
        ),
        value if crate::owner::native_result(&value) => true,
        _ => crate::owner::boolean_host(ctx.host, "matrix.call.is_explicit_matrix", &e),
    };
    if !explicit {
        return Ok((e, Kind::Plain));
    }
    let m = crate::owner::data_host::<bela_core::matrix_data::Matrix, _>(
        ctx.core,
        ctx.host,
        "matrix.data",
        &e,
    )?;
    let immutable = ctx.host.type_name(&e).starts_with("Immutable");
    if crate::owner::boolean_host(ctx.host, "matrix.call.matrix_is_sparse", &e) {
        // `Tuple(*SparseMatrix(e).todok().items())`
        let items = match crate::owner::data_host::<
            Option<Vec<((usize, usize), bela_core::Expr)>>,
            _,
        >(ctx.core, ctx.host, "matrix.call.matrix_items", &e)?
        {
            Some(items) => items,
            None => m.stored_items().map(|(k, x)| (k, x.clone())).collect(),
        };
        let pairs = items
            .into_iter()
            .map(|((i, j), x)| {
                let ij = ctx
                    .core
                    .tuple(&[ctx.core.integer(i as i64), ctx.core.integer(j as i64)])?;
                Ok(ctx.core.tuple(&[ij, x])?)
            })
            .collect::<Result<Vec<_>>>()?;
        let (rows, cols) = (m.rows, m.cols);
        return Ok((tuple(ctx, pairs)?, Kind::Sparse(e, rows, cols, immutable)));
    }
    let kind = Kind::Dense(m.rows, m.cols, immutable);
    Ok((tuple(ctx, m.data)?, kind))
}

/// The reduced form of a flattened matrix input, as SymPy rebuilds it.
fn unflatten(ctx: &Ctx<'_>, r: Value, kind: Kind) -> Result<Value> {
    let entries = |r: &Value| -> Result<Vec<Expr>> {
        let e = ctx.convert(r)?;
        Ok(e.args().to_vec())
    };
    Ok(match kind {
        Kind::Plain => r,
        Kind::Dense(rows, cols, immutable) => {
            let m = Matrix::new(rows, cols, entries(&r)?);
            let class = if immutable {
                "ImmutableDense"
            } else {
                "MutableDense"
            };
            crate::owner::native_construct(
                "matrix.result",
                crate::owner::snapshot("matrix.storage-read", m),
                &[Value::str(class)],
            )
        }
        Kind::Sparse(like, rows, cols, immutable) => {
            let mut m = Matrix::zeros(ctx.core, rows, cols);
            for kv in entries(&r)? {
                let a = kv.args();
                let ij = a[0].args();
                let idx = |x: &Expr| -> Result<usize> {
                    ctx.index(&Value::Expr(x.clone()), "key")
                        .map(|i| i as usize)
                };
                let (i, j) = (idx(&ij[0])?, idx(&ij[1])?);
                m.data[i * cols + j] = a[1].clone();
            }
            if immutable {
                crate::owner::query_host(
                    ctx.core,
                    ctx.host,
                    "matrix.call.matrix_like",
                    &like,
                    &[crate::owner::snapshot("matrix.storage-read", m)],
                )?
            } else {
                crate::owner::native_construct(
                    "matrix.result",
                    crate::owner::snapshot("matrix.storage-read", m),
                    &[Value::str("MutableSparse")],
                )
            }
        }
    })
}

/// `cse`'s keyword arguments.
struct Kw {
    symbols: Value,
    optimizations: Value,
    postprocess: Value,
    order: Value,
    ignore: Value,
}

fn cse(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let kw = Kw {
        symbols: a.value(1),
        optimizations: a.value(2),
        postprocess: a.value(3),
        order: a.value(4),
        ignore: a.value(5),
    };
    if !a.truthy(ctx, 6)? {
        let (r, red) = homogeneous(ctx, a.value(0), &kw)?;
        return Ok(Value::Tuple(vec![r, red]));
    }
    cse_list(ctx, a.value(0), &kw)
}

/// `_cse_homogeneous`: `cse(exprs, list=False)`, the reduced expressions
/// in the container they came in.
fn homogeneous(ctx: &Ctx<'_>, exprs: Value, kw: &Kw) -> Result<(Value, Value)> {
    if ctx.string_value(&exprs).is_some() {
        let (r, red) = homogeneous(ctx, ctx.sympify(&exprs)?, kw)?;
        return Ok((r, Value::str(&ctx.host.repr(&red)?)));
    }
    let t = ctx.host.type_name(&exprs);
    match (&exprs, t.as_str()) {
        (Value::List(_), _) | (Value::Tuple(_), _) | (Value::Set(_), _) | (_, "set") => {
            let (r, red) = unpack(ctx, cse_list(ctx, exprs.clone(), kw)?)?;
            let items = iterate(ctx, &red)?;
            let red = match (&exprs, t.as_str()) {
                (Value::List(_), _) => Value::List(items),
                (Value::Tuple(_), _) => Value::Tuple(items),
                _ => Value::Set(dedup(items)),
            };
            return Ok((r, red));
        }
        _ => {}
    }
    if let Some(Items::Mapping(kv)) = mapping(ctx, &exprs)? {
        let values = kv.iter().map(|(_, v)| v.clone()).collect();
        let (r, red) = unpack(ctx, cse_list(ctx, Value::List(values), kw)?)?;
        let out = kv
            .into_iter()
            .map(|(k, _)| k)
            .zip(iterate(ctx, &red)?)
            .collect();
        return Ok((r, Value::Dict(out)));
    }
    match cse_list(ctx, exprs.clone(), kw).and_then(|o| unpack(ctx, o)) {
        Ok((r, red)) => {
            let mut red = iterate(ctx, &red)?;
            if red.len() != 1 {
                return Err(type_error("expected one reduced expression".into()));
            }
            Ok((r, red.pop().expect("one")))
        }
        // For example `mpf` objects.
        Err(NativeError::Core(Error::Type(_))) => Ok((Value::List(vec![]), exprs)),
        Err(e) => Err(e),
    }
}

/// A `dict` argument's items (a mapping value, or a host `dict`).
fn mapping(ctx: &Ctx<'_>, v: &Value) -> Result<Option<Items>> {
    match v {
        Value::Dict(kv) => Ok(Some(Items::Mapping(kv.clone()))),
        Value::Foreign(_) if ctx.host.type_name(v) == "dict" => ctx.items(v),
        _ => Ok(None),
    }
}

fn dedup(items: Vec<Value>) -> Vec<Value> {
    let mut out: Vec<Value> = Vec::with_capacity(items.len());
    for x in items {
        if !out.iter().any(|y| crate::context::native_eq(y, &x)) {
            out.push(x);
        }
    }
    out
}

/// `(replacements, reduced)` of a pair.
fn unpack(ctx: &Ctx<'_>, pair: Value) -> Result<(Value, Value)> {
    let items = iterate(ctx, &pair)?;
    <[Value; 2]>::try_from(items)
        .map(|[a, b]| (a, b))
        .map_err(|_| {
            NativeError::Core(Error::InvalidArgument(
                "expected (replacements, reduced)".into(),
            ))
        })
}

/// `cse(exprs, ..., list=True)`: `(replacements, reduced)`, or what
/// `postprocess` makes of them.
fn cse_list(ctx: &Ctx<'_>, exprs: Value, kw: &Kw) -> Result<Value> {
    let exprs = match exprs {
        Value::Int(_) | Value::Float(_) | Value::Bool(_) => ctx.sympify(&exprs)?,
        e => e,
    };
    let items =
        if (match &(exprs) {
            Value::Expr(_) => true,
            Value::Payload(__n16_payload_0)
                if bela_native_polys::models::transport::POLY
                    .borrow(&__n16_payload_0)
                    .is_some_and(|__n16_data| matches!(__n16_data, _)) =>
            {
                let _ = bela_native_polys::models::transport::POLY
                    .borrow(&__n16_payload_0)
                    .expect("checked descriptor");
                true
            }
            _ => false,
        }) || crate::owner::boolean_host(ctx.host, "matrix.call.is_explicit_matrix", &exprs)
        {
            vec![exprs]
        } else {
            iterate(ctx, &exprs)?
        };
    let mut kinds = Vec::with_capacity(items.len());
    let mut temp = Vec::with_capacity(items.len());
    for e in items {
        let (t, k) = flatten(ctx, e)?;
        temp.push(t);
        kinds.push(k);
    }
    let steps = steps(ctx, &kw.optimizations, true)?;
    let reduced_in = temp
        .into_iter()
        .map(|e| preprocess(ctx, e, &steps))
        .collect::<Result<Vec<_>>>()?;
    // The Basic inputs go through the engine; the rest come back as given.
    let roots: Vec<Expr> = reduced_in
        .iter()
        .filter_map(|v| v.as_expr().cloned())
        .collect();
    let ignore = if kw.ignore.is_none() {
        // SymPy's iteration over `None`.
        return Err(type_error("'NoneType' object is not iterable".into()));
    } else {
        iterate(ctx, &kw.ignore)?
            .iter()
            .filter_map(|v| ctx.sympify(v).ok()?.as_expr().cloned())
            .collect()
    };
    let options = CseOptions {
        canonical: ctx.string_value(&kw.order).is_none_or(|o| o != "none"),
        ignore,
    };
    let usual = kw.symbols.is_none()
        && kw.postprocess.is_none()
        && steps.is_empty()
        && options.canonical
        && options.ignore.is_empty();
    let known = usual.then(|| remembered(&roots)).flatten();
    let result = if let Some(known) = known {
        known
    } else if kw.symbols.is_none() {
        let mut n = 0usize;
        let mut next = || {
            let s = ctx.core.symbol(&format!("x{n}"));
            n += 1;
            Ok(Some(s))
        };
        cse_with(&roots, &options, &mut next)?
    } else {
        let it = ctx.host.iterator(&kw.symbols)?;
        let mut pending: Option<NativeError> = None;
        let mut next = || -> bela_core::Result<Option<Expr>> {
            match ctx.host.next_item(&it) {
                Ok(None) => Ok(None),
                Ok(Some(Value::Expr(e))) if matches!(e.node(), bela_core::Node::Symbol(_)) => {
                    Ok(Some(e))
                }
                // `tree_cse` reads each symbol's `name`.
                Ok(Some(v)) => {
                    let m = format!(
                        "'{}' object has no attribute 'name'",
                        ctx.host.type_name(&v)
                    );
                    pending = Some(NativeError::Core(Error::Attribute(m.clone())));
                    Err(Error::Attribute(m))
                }
                Err(e) => {
                    pending = Some(e);
                    Err(Error::Type("symbols iterator failed".into()))
                }
            }
        };
        let r = cse_with(&roots, &options, &mut next);
        if let Some(e) = pending {
            return Err(e);
        }
        r?
    };
    let replacements = result
        .replacements
        .into_iter()
        .map(|(s, v)| {
            Ok(Value::Tuple(vec![
                Value::Expr(s),
                postprocess_(ctx, Value::Expr(v), &steps)?,
            ]))
        })
        .collect::<Result<Vec<_>>>()?;
    let mut engine = result.reduced.into_iter();
    let mut reduced = Vec::with_capacity(reduced_in.len());
    for (e, kind) in reduced_in.into_iter().zip(kinds) {
        let r = match e {
            Value::Expr(_) => Value::Expr(engine.next().expect("one per root")),
            other => other,
        };
        let r = postprocess_(ctx, r, &steps)?;
        reduced.push(unflatten(ctx, r, kind)?);
    }
    let (replacements, reduced) = (Value::List(replacements), Value::List(reduced));
    if kw.postprocess.is_none() {
        return Ok(Value::Tuple(vec![replacements, reduced]));
    }
    ctx.call_value(&kw.postprocess, vec![replacements, reduced])
}

/// `r` as `(symbol, expression)` pairs.
fn pairs(ctx: &Ctx<'_>, r: &Value) -> Result<Vec<(Expr, Expr)>> {
    iterate(ctx, r)?
        .iter()
        .map(|p| {
            let items = iterate(ctx, p)?;
            let (k, v) = match items.as_slice() {
                [k, v] => (k, v),
                _ => {
                    return Err(NativeError::Core(Error::InvalidArgument(
                        "expected (symbol, expression) pairs".into(),
                    )));
                }
            };
            Ok((ctx.convert(k)?, ctx.sympify_expr(v)?))
        })
        .collect()
}

fn pair_tuples(ctx: &Ctx<'_>, r: Vec<(Expr, Expr)>) -> Result<Vec<Value>> {
    r.into_iter()
        .map(|(k, v)| Ok(Value::Expr(ctx.core.tuple(&[k, v])?)))
        .collect()
}

/// `reps_toposort(r)`: `(k1, v1)` before `(k2, v2)` when `k1` is in
/// `v2`'s free symbols (as `Tuple`s).
fn reps_toposort(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let r = pairs(ctx, &a.value(0))?;
    let sorted = postprocess::reps_toposort(ctx.core, &r)?;
    Ok(Value::List(pair_tuples(ctx, sorted)?))
}

/// `cse_separate(r, e)`: equations `Eq(symbol, expr)` move from the
/// expressions to the replacements, sorted by `reps_toposort`.
fn cse_separate(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let r = pairs(ctx, &a.value(0))?;
    let e = iterate(ctx, &a.value(1))?
        .iter()
        .map(|x| ctx.sympify_expr(x))
        .collect::<Result<Vec<_>>>()?;
    let (r, rest) = postprocess::cse_separate(ctx.core, &r, &e)?;
    Ok(Value::List(vec![
        Value::List(pair_tuples(ctx, r)?),
        Value::List(rest.into_iter().map(Value::Expr).collect()),
    ]))
}

/// `cse_release_variables(r, e)`: the replacements and the expressions as
/// `(symbol, expr)` pairs, with `(symbol, None)` once a symbol is no
/// longer needed; the expressions become the symbols `_0, _1, ...`.
fn cse_release_variables(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let (r, e) = (a.value(0), a.value(1));
    if !ctx.truthy(&r)? {
        return Ok(Value::Tuple(vec![r, e]));
    }
    // Mutable matrices (not Basic) go through as their immutable forms and
    // come back as themselves.
    let mut items = Vec::new();
    let mut originals: Vec<(Expr, Value)> = Vec::new();
    for x in iterate(ctx, &e)? {
        if !matches!(x, Value::Expr(_))
            && crate::owner::boolean_host(ctx.host, "matrix.call.is_explicit_matrix", &x)
        {
            let m = bela_core::matrix_node::from_matrix(
                ctx.core,
                &crate::owner::data_host::<bela_core::matrix_data::Matrix, _>(
                    ctx.core,
                    ctx.host,
                    "matrix.data",
                    &x,
                )?,
            );
            originals.push((m.clone(), x));
            items.push(m);
        } else {
            items.push(ctx.sympify_expr(&x)?);
        }
    }
    let (rv, esyms) = postprocess::cse_release_variables(ctx.core, &pairs(ctx, &r)?, &items)?;
    let out = rv
        .into_iter()
        .map(|(s, v)| {
            let v = match v {
                Some(v) => match originals.iter().find(|(m, _)| *m == v) {
                    Some((_, o)) => o.clone(),
                    None => Value::Expr(v),
                },
                None => Value::None,
            };
            Value::Tuple(vec![Value::Expr(s), v])
        })
        .collect();
    Ok(Value::Tuple(vec![
        Value::List(out),
        Value::Tuple(esyms.into_iter().map(Value::Expr).collect()),
    ]))
}
