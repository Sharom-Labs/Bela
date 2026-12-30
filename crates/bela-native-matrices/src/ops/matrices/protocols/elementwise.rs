//! The element-wise methods (`applyfunc` and the methods SymPy defines
//! through it: `xreplace`, `doit`, `evalf`/`n`, `expand`, `simplify`,
//! `diff`, `integrate`, `limit`), `jacobian`, `hstack`/`vstack` and the
//! entry views `tolist`, `todok`, `values`.
//!
//! Each entry's method is the entry's own (a host class overriding
//! `evalf` keeps it, as SymPy's `lambda x: x.evalf(...)` does), otherwise
//! the table operation. `applyfunc` follows SymPy's `_eval_applyfunc`:
//! the function is called once per stored entry, in storage order (a
//! mutable matrix keeps its assignment order, from the host), then once on
//! zero when the matrix has a zero entry.
#[allow(unused_imports)]
use bela_matrix::prelude::*;
#[allow(unused_imports)]
use bela_native_matrix_support as matrix_owner;
#[allow(unused_imports)]
use bela_native_matrix_support::MatrixHost as _;

use bela_core::hash::ExprMap;
use bela_core::matrix_data::Matrix;
use bela_core::matrix_data::MatrixError;
use bela_core::{Error, Expr};
use bela_native_polys::ops::polys::{CANCEL, FACTOR, options::Options};
use bela_polytools::options::PolyOpts;
use bela_polytools::prelude::{PolyCancellationContext as _, PolytoolsFactorContext as _};

use super::{call_method, matrix_method, recv, same};
use crate::bind::Args;
use crate::context::Ctx;
use crate::error::{NativeError, Result};
use crate::op::{Lit, Op, Param, Ty, kwonly, opt, pos, varargs, varkw};
use crate::value::Value;

const SELF: Param = pos("self", Ty::Matrix);

matrix_method!(
    APPLYFUNC,
    "applyfunc",
    &[SELF, pos("f", Ty::Callable)],
    Ty::Matrix,
    applyfunc
);
pub static SPARSE_APPLYFUNC: Op = Op::method(
    "SparseRepMatrix.applyfunc",
    "sympy.matrices.sparse.SparseRepMatrix.applyfunc",
    "SparseRepMatrix",
    &[SELF, pos("f", Ty::Callable)],
    Ty::Matrix,
    sparse_applyfunc,
);
/// The deprecated mixins' `applyfunc`: `self._new(rows, cols, [f(x) for
/// x in self])`, a call per entry.
pub static OPERATIONS_APPLYFUNC: Op = Op::method(
    "MatrixOperations.applyfunc",
    "sympy.matrices.common.MatrixOperations.applyfunc",
    "MatrixOperations",
    &[SELF, pos("f", Ty::Callable)],
    Ty::Matrix,
    cellwise_applyfunc,
);
matrix_method!(
    XREPLACE,
    "xreplace",
    &[SELF, pos("rule", Ty::Any)],
    Ty::Matrix,
    xreplace
);
const REPLACE_PARAMS: &[Param] = &[
    SELF,
    pos("F", Ty::Any),
    pos("G", Ty::Any),
    opt("map", Ty::Truthy, Lit::Bool(false)),
    opt("simultaneous", Ty::Truthy, Lit::Bool(true)),
    opt("exact", Ty::Any, Lit::None),
];
matrix_method!(REPLACE, "replace", REPLACE_PARAMS, Ty::Any, replace);
/// The deprecated mixins' `replace`: `self.applyfunc(lambda x:
/// x.replace(F, G, map=map, ...))` (with `map`, each entry becomes the
/// pair, a `Tuple`).
pub static OPERATIONS_REPLACE: Op = Op::method(
    "MatrixOperations.replace",
    "sympy.matrices.common.MatrixOperations.replace",
    "MatrixOperations",
    REPLACE_PARAMS,
    Ty::Matrix,
    cellwise_replace,
);
matrix_method!(DOIT, "doit", &[SELF, varkw("hints")], Ty::Matrix, doit);
matrix_method!(
    EVALF,
    "evalf",
    &[
        SELF,
        opt("n", Ty::Any, Lit::Int(15)),
        opt("subs", Ty::Any, Lit::None),
        opt("maxn", Ty::Any, Lit::Int(100)),
        opt("chop", Ty::Any, Lit::Bool(false)),
        opt("strict", Ty::Any, Lit::Bool(false)),
        opt("quad", Ty::Any, Lit::None),
        opt("verbose", Ty::Any, Lit::Bool(false)),
    ],
    Ty::Matrix,
    evalf
);
matrix_method!(
    N,
    "n",
    &[SELF, varargs("args", Ty::Any), varkw("kwargs")],
    Ty::Matrix,
    n
);
matrix_method!(
    EXPAND,
    "expand",
    &[
        SELF,
        opt("deep", Ty::Any, Lit::Bool(true)),
        opt("modulus", Ty::Any, Lit::None),
        opt("power_base", Ty::Any, Lit::Bool(true)),
        opt("power_exp", Ty::Any, Lit::Bool(true)),
        opt("mul", Ty::Any, Lit::Bool(true)),
        opt("log", Ty::Any, Lit::Bool(true)),
        opt("multinomial", Ty::Any, Lit::Bool(true)),
        opt("basic", Ty::Any, Lit::Bool(true)),
        varkw("hints"),
    ],
    Ty::Matrix,
    expand
);
matrix_method!(
    SIMPLIFY,
    "simplify",
    &[SELF, varkw("kwargs")],
    Ty::Matrix,
    simplify
);
matrix_method!(
    DIFF,
    "diff",
    &[
        SELF,
        varargs("args", Ty::Any),
        crate::op::kwonly("evaluate", Ty::Truthy, Lit::Bool(true)),
        varkw("kwargs"),
    ],
    Ty::Any,
    diff
);
matrix_method!(
    INTEGRATE,
    "integrate",
    &[SELF, varargs("args", Ty::Any), varkw("kwargs")],
    Ty::Matrix,
    integrate
);
matrix_method!(
    LIMIT,
    "limit",
    &[SELF, varargs("args", Ty::Any)],
    Ty::Matrix,
    limit
);
matrix_method!(
    JACOBIAN,
    "jacobian",
    &[
        SELF,
        pos("X", Ty::Any),
        kwonly("bela", Ty::Any, Lit::None),
    ],
    Ty::Matrix,
    jacobian
);
pub static HSTACK: Op = Op::method(
    "MatrixBase.hstack",
    "sympy.matrices.matrixbase.MatrixBase.hstack",
    "MatrixBase",
    &[pos("cls", Ty::Any), varargs("args", Ty::Any)],
    Ty::Matrix,
    hstack,
)
.classmethod();
pub static VSTACK: Op = Op::method(
    "MatrixBase.vstack",
    "sympy.matrices.matrixbase.MatrixBase.vstack",
    "MatrixBase",
    &[pos("cls", Ty::Any), varargs("args", Ty::Any)],
    Ty::Matrix,
    vstack,
)
.classmethod();
/// `MutableDenseMatrix.simplify(**kwargs)`: each stored entry replaced in
/// place by `simplify(entry, **kwargs)`, in storage order (an engine-owned
/// mutable matrix too, C's `_mutable_matrix`). An immutable value, which
/// SymPy can't pass here, gets the simplified matrix.
pub static DENSE_SIMPLIFY: Op = Op::method(
    "MutableDenseMatrix.simplify",
    "sympy.matrices.dense.MutableDenseMatrix.simplify",
    "MutableDenseMatrix",
    &[SELF, varkw("kwargs")],
    Ty::Any,
    simplify_in_place,
);
matrix_method!(
    HAS,
    "has",
    &[SELF, varargs("patterns", Ty::Any)],
    Ty::Truthy,
    has
);
matrix_method!(
    ATOMS,
    "atoms",
    &[SELF, varargs("types", Ty::Any)],
    Ty::Any,
    atoms
);
matrix_method!(TOLIST, "tolist", &[SELF], Ty::Any, tolist);
matrix_method!(TODOK, "todok", &[SELF], Ty::Any, todok);
matrix_method!(VALUES, "values", &[SELF], Ty::Any, values);

/// The stored (nonzero) entries of `v` in storage order.
fn stored(ctx: &Ctx<'_>, v: &Value, m: &Matrix) -> Result<Vec<((usize, usize), Expr)>> {
    if let Some(items) = ctx.host.matrix_items(v)? {
        return Ok(items);
    }
    Ok(m.stored_items().map(|(k, e)| (k, e.clone())).collect())
}

/// SymPy's `_eval_applyfunc`: `f` on each stored entry (in storage order,
/// a repeated value keeping its last image), then on zero when an entry
/// is zero; the images of the entries.
fn map_entries(
    ctx: &Ctx<'_>,
    v: &Value,
    m: &Matrix,
    mut f: impl FnMut(&Expr) -> Result<Expr>,
) -> Result<Matrix> {
    let items = stored(ctx, v, m)?;
    let mut images: bela_core::hash::ExprMap<Expr> = Default::default();
    for (_, e) in &items {
        let image = f(e)?;
        images.insert(e.clone(), image);
    }
    let size = m.rows * m.cols;
    let mut data = if items.len() < size {
        let zero = ctx.core.zero();
        vec![f(&zero)?; size]
    } else {
        vec![ctx.core.zero(); size]
    };
    for ((i, j), e) in &items {
        data[i * m.cols + j] = images[e].clone();
    }
    Ok(Matrix::new(m.rows, m.cols, data))
}

/// [`map_entries`] for images that are any values, sympified when the
/// matrix is built (after every call), as `applyfunc` does.
fn map_entries_sympified(
    ctx: &Ctx<'_>,
    v: &Value,
    m: &Matrix,
    mut f: impl FnMut(&Expr) -> Result<Value>,
) -> Result<Matrix> {
    let items = stored(ctx, v, m)?;
    let mut images: Vec<(Expr, Value)> = Vec::with_capacity(items.len());
    for (_, e) in &items {
        images.push((e.clone(), f(e)?));
    }
    let size = m.rows * m.cols;
    let fill = if items.len() < size {
        Some(f(&ctx.core.zero())?)
    } else {
        None
    };
    let mut last: bela_core::hash::ExprMap<Value> = Default::default();
    for (e, x) in images {
        last.insert(e, x);
    }
    let mut data = match &fill {
        Some(z) => vec![ctx.sympify_expr(z)?; size],
        None => vec![ctx.core.zero(); size],
    };
    for ((i, j), e) in &items {
        data[i * m.cols + j] = ctx.sympify_expr(&last[e])?;
    }
    Ok(Matrix::new(m.rows, m.cols, data))
}

/// `self.applyfunc(lambda x: x.<op>(*args, **kwargs))`.
fn each(
    ctx: &Ctx<'_>,
    a: &Args,
    op: &'static Op,
    args: Vec<Value>,
    kwargs: Vec<(&str, Value)>,
) -> Result<Value> {
    let s = a.value(0);
    let m = ctx.host.matrix(&s)?;
    let pre = bela_native_matrix_support::parallel::each_images(ctx, &m.data, op, &args, &kwargs)?;
    let r = map_entries(ctx, &s, &m, |e| {
        if let Some(x) = pre.as_ref().and_then(|p| p.get(e)) {
            return Ok(x.clone());
        }
        let r = call_method(
            ctx,
            op,
            Value::Expr(e.clone()),
            args.clone(),
            kwargs.clone(),
        )?;
        ctx.convert(&r)
    })?;
    Ok(same(r))
}

fn kwargs(a: &Args) -> Vec<(&str, Value)> {
    a.varkw
        .iter()
        .map(|(k, v)| (k.as_str(), v.clone()))
        .collect()
}

/// `callable(f)`.
fn callable(ctx: &Ctx<'_>, f: &Value) -> bool {
    ctx.host.is_callable(f) || ctx.host.has_attr(f, "__call__")
}

fn not_callable() -> NativeError {
    NativeError::Core(Error::Type("`f` must be callable.".into()))
}

fn applyfunc_images(ctx: &Ctx<'_>, data: &[Expr], f: &Value) -> Result<Option<ExprMap<Expr>>> {
    use matrix_owner::parallel::entries::{self, container, run_with};

    if !bela_core::par::may_run(data.len()) {
        return Ok(None);
    }
    let Some(op) = ctx.host.native_function(f) else {
        return Ok(None);
    };
    let factor = std::ptr::eq(op, &FACTOR);
    if factor || std::ptr::eq(op, &CANCEL) {
        // Polynomial options belong to the operation owner, not to the
        // matrix scheduler shared by crates that don't use polynomial ops.
        let opts = Options::build(ctx, &[], &[])?.poly_opts();
        if factor {
            let opts = PolyOpts {
                fraction: true,
                ..opts
            };
            return run_with(
                ctx,
                data,
                true,
                |c, e| c.factor_opts(e, &opts, false).ok(),
                |e| !container(e),
            );
        }
        return run_with(
            ctx,
            data,
            true,
            |c, e| c.cancel_opts(e, &opts).ok(),
            |e| !container(e),
        );
    }
    entries::applyfunc_images(ctx, data, op)
}

fn applyfunc(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let f = a.value(1);
    if !callable(ctx, &f) {
        return Err(not_callable());
    }
    let s = a.value(0);
    let m = ctx.host.matrix(&s)?;
    // The images are sympified when the matrix is built (a Python tuple
    // becomes a `Tuple`), after every call.
    let items = stored(ctx, &s, &m)?;
    let pre = applyfunc_images(ctx, &m.data, &f)?;
    let call = |e: Expr| match pre.as_ref().and_then(|p| p.get(&e)) {
        Some(x) => Ok(Value::Expr(x.clone())),
        None => ctx.call_value(&f, vec![Value::Expr(e)]),
    };
    let mut images: Vec<(Expr, Value)> = Vec::with_capacity(items.len());
    for (_, e) in &items {
        let image = call(e.clone())?;
        images.push((e.clone(), image));
    }
    let size = m.rows * m.cols;
    let fill = if items.len() < size {
        Some(call(ctx.core.zero())?)
    } else {
        None
    };
    let mut last: bela_core::hash::ExprMap<Value> = Default::default();
    for (e, v) in images {
        last.insert(e, v);
    }
    // `fzero is not S.Zero`: the flat list of images, each sympified in
    // turn; otherwise `from_dok`, sympifying the stored images.
    let zero = ctx.core.zero();
    let flat = match &fill {
        Some(Value::Expr(z)) => *z != zero,
        Some(_) => true,
        None => false,
    };
    let mut data = vec![zero; size];
    if let (true, Some(fill)) = (flat, &fill) {
        let mut cells: Vec<Option<&Value>> = vec![None; size];
        for ((i, j), e) in &items {
            cells[i * m.cols + j] = Some(&last[e]);
        }
        for (k, c) in cells.into_iter().enumerate() {
            data[k] = ctx.sympify_expr(c.unwrap_or(fill))?;
        }
    } else {
        for ((i, j), e) in &items {
            data[i * m.cols + j] = ctx.sympify_expr(&last[e])?;
        }
    }
    Ok(same(Matrix::new(m.rows, m.cols, data)))
}

/// `M.replace(F, G, map, simultaneous, exact)`: each entry's
/// `replace` (SymPy's `applyfunc` order), with `map` the matrix and the
/// union of the entries' mappings.
fn replace(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let s = a.value(0);
    let m = ctx.host.matrix(&s)?;
    let (query, value, exact) = (a.value(1), a.value(2), a.value(5));
    let map = a.truthy(ctx, 3)?;
    let simultaneous = a.truthy(ctx, 4)?;
    let mut d: Vec<(Value, Value)> = vec![];
    let r = map_entries_sympified(ctx, &s, &m, |e| {
        let (rv, mapping) =
            crate::ops::basic::replace(ctx, e, &query, &value, simultaneous, &exact)?;
        if map {
            // `d.update(dij)`
            for (k, v) in mapping {
                match d.iter_mut().find(|(x, _)| crate::context::native_eq(x, &k)) {
                    Some(slot) => slot.1 = v,
                    None => d.push((k, v)),
                }
            }
        }
        Ok(rv)
    })?;
    if map {
        return Ok(Value::Tuple(vec![same(r), Value::Dict(d)]));
    }
    Ok(same(r))
}

/// `MatrixOperations.replace`: [`replace`] on every cell in turn, with
/// `map` each image the pair `(entry, mapping)`.
fn cellwise_replace(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let m = recv(ctx, a)?;
    let (query, value, exact) = (a.value(1), a.value(2), a.value(5));
    let map = a.truthy(ctx, 3)?;
    let simultaneous = a.truthy(ctx, 4)?;
    let mut images = Vec::with_capacity(m.data.len());
    for e in &m.data {
        let (rv, mapping) =
            crate::ops::basic::replace(ctx, e, &query, &value, simultaneous, &exact)?;
        images.push(if map {
            Value::Tuple(vec![rv, Value::Dict(mapping)])
        } else {
            rv
        });
    }
    let data = images
        .iter()
        .map(|v| ctx.sympify_expr(v))
        .collect::<Result<Vec<_>>>()?;
    Ok(same(Matrix::new(m.rows, m.cols, data)))
}

fn cellwise_applyfunc(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let f = a.value(1);
    if !callable(ctx, &f) {
        return Err(not_callable());
    }
    let m = recv(ctx, a)?;
    let images = m
        .data
        .iter()
        .map(|e| ctx.host.call(&f, vec![Value::Expr(e.clone())]))
        .collect::<Result<Vec<_>>>()?;
    let data = images
        .iter()
        .map(|v| ctx.sympify_expr(v))
        .collect::<Result<Vec<_>>>()?;
    Ok(same(Matrix::new(m.rows, m.cols, data)))
}

/// `SparseRepMatrix.applyfunc(f)`: `f` on each stored entry in storage
/// order; an image equal to zero (`False`, `0.0`) is not stored.
fn sparse_applyfunc(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let f = a.value(1);
    if !callable(ctx, &f) {
        return Err(not_callable());
    }
    let s = a.value(0);
    let m = ctx.host.matrix(&s)?;
    let mut data = vec![ctx.core.zero(); m.rows * m.cols];
    for ((i, j), e) in stored(ctx, &s, &m)? {
        let image = ctx.host.call(&f, vec![Value::Expr(e)])?;
        let (x, zero) = match image {
            Value::Bool(b) => (ctx.core.boolean(b), !b),
            Value::Float(x) => (ctx.core.float(x), x == 0.0),
            v => {
                // `fv != 0`: a zero number (`0.0` too) is not stored.
                let x = ctx.basic(&v)?;
                let z = x.as_number().is_some_and(|n| n.is_zero());
                (x, z)
            }
        };
        if !zero {
            data[i * m.cols + j] = x;
        }
    }
    Ok(same(Matrix::new(m.rows, m.cols, data)))
}

fn xreplace(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    each(
        ctx,
        a,
        &crate::ops::basic::XREPLACE,
        vec![a.value(1)],
        vec![],
    )
}

/// `x.doit(**hints)`: the entry's own `doit` (natively the engine's).
fn doit(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let s = a.value(0);
    let m = ctx.host.matrix(&s)?;
    let kw: Vec<(String, Value)> = a.varkw.clone();
    let r = map_entries(ctx, &s, &m, |e| {
        let v = Value::Expr(e.clone());
        if ctx.host.overrides(&v, "doit") {
            let r = ctx.host.call_method(&v, "doit", vec![], kw.clone())?;
            ctx.convert(&r)
        } else {
            Ok(ctx.core.doit(e)?)
        }
    })?;
    Ok(same(r))
}

fn evalf(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let names = ["subs", "maxn", "chop", "strict", "quad", "verbose"];
    let kw = names
        .iter()
        .enumerate()
        .map(|(i, k)| (*k, a.value(i + 2)))
        .collect();
    each(ctx, a, &crate::ops::basic::EVALF, vec![a.value(1)], kw)
}

/// `self.evalf(*args, **kwargs)` (the receiver's own `evalf`).
fn n(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    call_method(ctx, &EVALF, a.value(0), a.varargs.clone(), kwargs(a))
}

fn expand(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let args = (1..=8).map(|i| a.value(i)).collect();
    each(ctx, a, &crate::ops::expand::EXPR_EXPAND, args, kwargs(a))
}

fn simplify(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    each(
        ctx,
        a,
        &crate::ops::expr_methods::BASIC_SIMPLIFY,
        vec![],
        kwargs(a),
    )
}

fn integrate(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    static INTEGRATE: crate::operation_ref::OperationRef =
        crate::operation_ref::OperationRef::new("Expr.integrate");
    each(ctx, a, &INTEGRATE, a.varargs.clone(), kwargs(a))
}

fn limit(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    each(
        ctx,
        a,
        &bela_native_matrix_support::parallel::refs::EXPR_LIMIT,
        a.varargs.clone(),
        vec![],
    )
}

/// Whether `v` differentiates each entry (`ArrayDerivative` by a scalar):
/// an expression that is not a matrix or array, or an `int`.
fn scalar_variable(ctx: &Ctx<'_>, v: &Value) -> bool {
    match v {
        Value::Int(_) => true,
        Value::Expr(e) => {
            !bela_matrices::is_matrix(e)
                && !bela_matrices::expressions::is_explicit(e)
                && !ctx.host.is_array_object(v)
        }
        _ => false,
    }
}

/// `M.diff(*args, evaluate=True)`: SymPy's `ArrayDerivative(self, *args,
/// evaluate=evaluate)`; by scalars each entry is differentiated, keeping
/// the matrix's class. Array variables and `evaluate=False` are the host's
/// `ArrayDerivative`.
fn diff(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let evaluate = a.truthy(ctx, 2)?;
    if evaluate && a.varargs.is_empty() {
        // `Derivative`'s rule: the one free symbol, else SymPy's error.
        let m = recv(ctx, a)?;
        let mut free: Vec<Expr> = vec![];
        for e in &m.data {
            for s in ctx.core.free_symbols(e) {
                if !free.contains(&s) {
                    free.push(s);
                }
            }
        }
        if free.len() != 1 {
            let shown = ctx.host.to_str(&a.value(0))?;
            let what = if free.is_empty() {
                "Since there are no variables in the expression, the variable(s) of \
                 differentiation must be supplied to differentiate"
            } else {
                "Since there is more than one variable in the expression, the variable(s) \
                 of differentiation must be supplied to differentiate"
            };
            let fill = bela_core::error_text::filldedent;
            return Err(NativeError::Core(Error::InvalidArgument(fill(&format!(
                "{what} {shown}"
            )))));
        }
        let x = Value::Expr(free.remove(0));
        return each(
            ctx,
            a,
            &bela_native_matrix_support::parallel::refs::EXPR_DIFF,
            vec![x],
            vec![],
        );
    }
    if evaluate && !a.varargs.is_empty() && a.varargs.iter().all(|v| scalar_variable(ctx, v)) {
        return each(
            ctx,
            a,
            &bela_native_matrix_support::parallel::refs::EXPR_DIFF,
            a.varargs.clone(),
            vec![],
        );
    }
    let s = a.value(0);
    let mut args = vec![s.clone()];
    args.extend(a.varargs.iter().cloned());
    let d = ctx.host.call_function(
        "sympy_bela.tensor.array.array_derivatives",
        "ArrayDerivative",
        args,
        vec![("evaluate".into(), Value::Bool(evaluate))],
    )?;
    if evaluate && !matches!(s, Value::Expr(_)) {
        return ctx.host.call_method(&d, "as_mutable", vec![], vec![]);
    }
    Ok(d)
}

/// `self._new(X)` for a variable list that is not a matrix.
fn new_like(ctx: &Ctx<'_>, s: &Value, x: &Value) -> Result<Matrix> {
    match ctx.host.call_method(s, "_new", vec![x.clone()], vec![]) {
        Ok(v) => super::matrix_of(ctx, &v),
        Err(NativeError::Core(Error::Unsupported(_))) => match x {
            Value::List(xs) | Value::Tuple(xs) => {
                let rows: Vec<Vec<Expr>> = xs
                    .iter()
                    .map(|r| match r {
                        Value::List(ys) | Value::Tuple(ys) => {
                            ys.iter().map(|y| ctx.convert(y)).collect()
                        }
                        y => Ok(vec![ctx.convert(y)?]),
                    })
                    .collect::<Result<_>>()?;
                let cols = rows.first().map_or(0, Vec::len);
                if rows.iter().any(|r| r.len() != cols) {
                    return Err(crate::error::transport(MatrixError::Value(
                        "mismatched dimensions".into(),
                    )));
                }
                Ok(Matrix::new(rows.len(), cols, rows.concat()))
            }
            _ => ctx.host.matrix(x),
        },
        Err(e) => Err(e),
    }
}

/// `M.jacobian(X)`: the `m x n` matrix of `self[j].diff(X[i])`.
fn jacobian(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let fewest = crate::ops::matrices::minimize::operations(ctx, &a.value(2))?;
    let s = a.value(0);
    let x = a.value(1);
    let v = if super::is_matrix_base(ctx, &x) {
        super::matrix_of(ctx, &x)?
    } else {
        new_like(ctx, &s, &x)?
    };
    let f = recv(ctx, a)?;
    let vector = |m: &Matrix, what: &str| -> Result<usize> {
        if m.rows == 1 {
            Ok(m.cols)
        } else if m.cols == 1 {
            Ok(m.rows)
        } else {
            Err(NativeError::Core(Error::Type(format!(
                "{what} must be a row or a column matrix"
            ))))
        }
    };
    let m = vector(&f, "``self``")?;
    let n = vector(&v, "X")?;
    // Engine expressions whose `diff` is `Expr.diff` straight to
    // `Derivative` (no host class, array or `Indexed`): the engine's
    // Jacobian.
    let plain = |e: &Expr| {
        !matches!(
            e.node(),
            bela_core::Node::Opaque(..)
                | bela_core::Node::Compound(bela_core::Compound::Tuple, _)
        ) && !bela_matrices::is_matrix(e)
            && bela_core::indexed::kind(e).is_none()
    };
    // ... and whose class keeps `Expr.diff` (not a vector or quaternion).
    let expr_diff = |e: &Expr| {
        let mro = bela_printing::mro::mro(e);
        mro.contains(&"Expr")
            && !mro
                .iter()
                .any(|c| matches!(*c, "BasisDependent" | "Quaternion"))
    };
    if f.data[..m].iter().all(|e| plain(e) && expr_diff(e)) && v.data[..n].iter().all(plain) {
        let fm = Matrix::new(m, 1, f.data[..m].to_vec());
        let vm = Matrix::new(n, 1, v.data[..n].to_vec());
        let core = ctx.core;
        let mut r = ctx.detached(|| core.matrix_jacobian(&fm, &vm))?;
        if fewest {
            let choose = || bela_codegen::fewest_operations::jacobian(core, r, &fm.data, &vm.data);
            r = ctx.detached(choose)?;
        }
        return Ok(same(r));
    }
    let mut data = Vec::with_capacity(m * n);
    for j in 0..m {
        for i in 0..n {
            let r = call_method(
                ctx,
                &bela_native_matrix_support::parallel::refs::EXPR_DIFF,
                Value::Expr(f.data[j].clone()),
                vec![Value::Expr(v.data[i].clone())],
                vec![],
            )?;
            data.push(ctx.convert(&r)?);
        }
    }
    Ok(same(Matrix::new(m, n, data)))
}

/// `reduce(type(args[0]).row_join, args)` (`col_join` for `vstack`);
/// `cls._new()` without arguments.
fn stack(ctx: &Ctx<'_>, a: &Args, rows: bool) -> Result<Value> {
    let Some(first) = a.varargs.first() else {
        return ctx
            .host
            .class_matrix(ctx.core, &a.value(0), Matrix::new(0, 0, vec![]));
    };
    let mut m = super::matrix_of(ctx, first)?;
    for b in &a.varargs[1..] {
        let other = super::matrix_of(ctx, b)?;
        m = if rows {
            m.row_join(&other)?
        } else {
            m.col_join(&other)?
        };
    }
    match first {
        Value::Payload(__matrix) if matrix_owner::values::borrow(&__matrix).is_some() => {
            let x = matrix_owner::values::borrow(&__matrix).expect("matrix reader");
            Ok(super::of(m, x.1))
        }
        _ => ctx.host.matrix_like(ctx.core, first, m),
    }
}

fn hstack(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    stack(ctx, a, true)
}

fn vstack(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    stack(ctx, a, false)
}

fn simplify_in_place(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let s = a.value(0);
    // An engine-owned mutable matrix (C's `_mutable_matrix`) is simplified
    // in place, as Python's: each stored entry, then None.
    if let Value::Shared(object) = &s
        && let Some(state) = object.typed::<bela_core::matrix_data::MatrixStorage>()
    {
        let m = bela_native_matrix_support::storage::matrix(object)?.expect("matrix storage");
        let mut images = vec![];
        for ((i, j), e) in m.stored_items() {
            let r = super::run_op(
                ctx,
                &bela_native_matrix_support::parallel::refs::SIMPLIFY,
                vec![Value::Expr(e.clone())],
                kwargs(a),
            )?;
            images.push((i, j, ctx.convert(&r)?));
        }
        let mut guard = state
            .lock()
            .map_err(|_| Error::Type("shared matrix state poisoned".into()))?;
        for (i, j, e) in images {
            guard.set(i, j, e);
        }
        return Ok(Value::None);
    }
    let mut m = ctx.host.matrix(&s)?;
    let mut in_place = true;
    let pre = bela_native_matrix_support::parallel::each_images(
        ctx,
        &m.data,
        &crate::ops::expr_methods::BASIC_SIMPLIFY,
        &[],
        &kwargs(a),
    )?;
    for ((i, j), e) in stored(ctx, &s, &m.clone())? {
        let r = match pre.as_ref().and_then(|p| p.get(&e)) {
            Some(x) => Value::Expr(x.clone()),
            None => super::run_op(
                ctx,
                &bela_native_matrix_support::parallel::refs::SIMPLIFY,
                vec![Value::Expr(e)],
                kwargs(a),
            )?,
        };
        if in_place {
            match ctx.host.matrix_setitem(&s, i, j, r.clone()) {
                Ok(()) => continue,
                Err(NativeError::Core(Error::Unsupported(_))) => in_place = false,
                Err(e) => return Err(e),
            }
        }
        m.data[i * m.cols + j] = ctx.convert(&r)?;
    }
    Ok(if in_place { Value::None } else { same(m) })
}

/// `M.has(*patterns)`: whether any mathematical entry has one of them.
fn has(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let s = a.value(0);
    let m = ctx.host.matrix(&s)?;
    let items = stored(ctx, &s, &m)?;
    // An implicit integer zero can match ordinary Basic.has patterns,
    // including classes. The storage count detects missing cells without
    // scanning the dense snapshot; search the implicit zero just once.
    let zero = (items.len() < m.data.len()).then(|| ctx.core.zero());
    for e in items.into_iter().map(|(_, e)| e).chain(zero) {
        let r = call_method(
            ctx,
            &crate::ops::basic::HAS,
            Value::Expr(e),
            a.varargs.clone(),
            vec![],
        )?;
        if ctx.truthy(&r)? {
            return Ok(Value::Bool(true));
        }
    }
    Ok(Value::Bool(false))
}

/// `M.atoms(*types)`: the types as classes (an instance stands for its
/// class; `Atom` by default), the atoms of the stored entries, and zero
/// when an entry is zero and zero is an instance.
fn atoms(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let s = a.value(0);
    let m = ctx.host.matrix(&s)?;
    let mut types = a
        .varargs
        .iter()
        .map(|t| {
            if ctx.host.is_type(t) {
                Ok(t.clone())
            } else {
                ctx.host.class_of(t)
            }
        })
        .collect::<Result<Vec<_>>>()?;
    if types.is_empty() {
        types.push(Value::Class("Atom".into()));
    }
    let items = stored(ctx, &s, &m)?;
    let mut seen = bela_core::hash::ExprSet::default();
    let mut out = vec![];
    let zero = ctx.core.zero();
    if items.len() < m.rows * m.cols
        && ctx
            .host
            .instances(std::slice::from_ref(&zero), &types)?
            .into_iter()
            .any(|b| b)
    {
        seen.insert(zero.clone());
        out.push(Value::Expr(zero));
    }
    for (_, e) in items {
        let r = call_method(
            ctx,
            &crate::ops::basic::ATOMS,
            Value::Expr(e),
            types.clone(),
            vec![],
        )?;
        let xs = match r {
            Value::Set(xs) | Value::List(xs) | Value::Tuple(xs) => xs,
            v => match ctx.host.iter_items(&v, false)? {
                Some(xs) => xs,
                None => vec![v],
            },
        };
        for x in xs {
            match &x {
                Value::Expr(e) if !seen.insert(e.clone()) => {}
                _ => out.push(x),
            }
        }
    }
    Ok(Value::Set(out))
}

/// `M.tolist()`: the rows as lists of the entries as the host holds them.
fn tolist(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let s = a.value(0);
    let (rows, cols, cells) = match ctx.host.matrix_cells(&s)? {
        Some(c) => c,
        None => {
            let m = ctx.host.matrix(&s)?;
            (
                m.rows,
                m.cols,
                m.data.into_iter().map(Value::Expr).collect(),
            )
        }
    };
    if rows == 0 {
        return Ok(Value::List(vec![]));
    }
    Ok(Value::List(
        (0..rows)
            .map(|i| Value::List(cells[i * cols..(i + 1) * cols].to_vec()))
            .collect(),
    ))
}

fn todok(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let s = a.value(0);
    let m = ctx.host.matrix(&s)?;
    Ok(Value::Dict(
        stored(ctx, &s, &m)?
            .into_iter()
            .map(|((i, j), e)| {
                (
                    Value::Tuple(vec![Value::int(i as i64), Value::int(j as i64)]),
                    Value::Expr(e),
                )
            })
            .collect(),
    ))
}

fn values(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let s = a.value(0);
    let m = ctx.host.matrix(&s)?;
    Ok(Value::List(
        stored(ctx, &s, &m)?
            .into_iter()
            .map(|(_, e)| Value::Expr(e))
            .collect(),
    ))
}
