//! The functions of `sympy.matrices.dense` (`eye`, `zeros`, `ones`,
//! `diag`, `jordan_cell`, the rotations, `hessian`, `wronskian`,
//! `casoratian`, `GramSchmidt`, `matrix_multiply_elementwise`), and the
//! `MatrixBase` methods `permute*`, `orthogonalize` and `rref_rhs`.
use bela_matrix::prelude::CalculusContext as _;
use bela_matrix::prelude::ReduceContext as _;
use bela_matrix::prelude::VectorsContext as _;
#[allow(unused_imports)]
use bela_matrix::prelude::*;
#[allow(unused_imports)]
use bela_native_matrix_support as matrix_owner;
#[allow(unused_imports)]
use bela_native_matrix_support::MatrixHost as _;

use bela_core::matrix_data::DetMethod;
use bela_core::matrix_data::Matrix;
use bela_core::matrix_data::MatrixError;
use bela_core::{Error, Expr, Number};

use super::classmethods::{DIAG, EYE, JORDAN_BLOCK, ONES, ZEROS};
use super::elimination::CallbackPolicy;
use super::shape::as_int;
use super::{MULTIPLY_ELEMENTWISE, call_method, matrix_method, matrix_of, run_op, same};
use crate::bind::Args;
use crate::context::Ctx;
use crate::error::{NativeError, Result};
use crate::op::{Kernel, Lit, Op, Param, Ty, kwonly, opt, pos, varargs, varkw};
use crate::{MatrixClass, Value};

const fn dense(name: &'static str, sympy: &'static str, params: &'static [Param], k: Kernel) -> Op {
    Op::function(name, sympy, params, Ty::Any, k)
}

macro_rules! dense_fn {
    ($stat:ident, $name:literal, $params:expr, $kernel:ident) => {
        pub static $stat: Op = dense(
            $name,
            concat!("sympy.matrices.dense.", $name),
            $params,
            $kernel,
        );
    };
}

const ARGS: &[Param] = &[varargs("args", Ty::Any), varkw("kwargs")];
const THETA: &[Param] = &[pos("theta", Ty::Expr)];

dense_fn!(DENSE_EYE, "eye", ARGS, eye);
dense_fn!(DENSE_ZEROS, "zeros", ARGS, zeros);
dense_fn!(DENSE_ONES, "ones", ARGS, ones);
dense_fn!(
    DENSE_DIAG,
    "diag",
    &[
        varargs("values", Ty::Any),
        kwonly("strict", Ty::Any, Lit::Bool(true)),
        kwonly("unpack", Ty::Any, Lit::Bool(false)),
        varkw("kwargs"),
    ],
    diag
);
dense_fn!(
    JORDAN_CELL,
    "jordan_cell",
    &[pos("eigenval", Ty::Any), pos("n", Ty::Any)],
    jordan_cell
);
dense_fn!(
    MATRIX_MULTIPLY_ELEMENTWISE,
    "matrix_multiply_elementwise",
    &[pos("A", Ty::Matrix), pos("B", Ty::Matrix)],
    matrix_multiply_elementwise
);
dense_fn!(
    ROT_GIVENS,
    "rot_givens",
    &[
        pos("i", Ty::Any),
        pos("j", Ty::Any),
        pos("theta", Ty::Expr),
        opt("dim", Ty::Any, Lit::Int(3)),
    ],
    rot_givens
);
dense_fn!(ROT_AXIS1, "rot_axis1", THETA, rot_axis1);
dense_fn!(ROT_AXIS2, "rot_axis2", THETA, rot_axis2);
dense_fn!(ROT_AXIS3, "rot_axis3", THETA, rot_axis3);
dense_fn!(ROT_CCW_AXIS1, "rot_ccw_axis1", THETA, rot_ccw_axis1);
dense_fn!(ROT_CCW_AXIS2, "rot_ccw_axis2", THETA, rot_ccw_axis2);
dense_fn!(ROT_CCW_AXIS3, "rot_ccw_axis3", THETA, rot_ccw_axis3);
dense_fn!(
    WRONSKIAN,
    "wronskian",
    &[
        pos("functions", Ty::Any),
        pos("var", Ty::Expr),
        opt("method", Ty::Any, Lit::Str("bareiss")),
    ],
    wronskian
);
dense_fn!(
    CASORATIAN,
    "casoratian",
    &[
        pos("seqs", Ty::Any),
        pos("n", Ty::Expr),
        opt("zero", Ty::Truthy, Lit::Bool(true)),
    ],
    casoratian
);
dense_fn!(
    HESSIAN,
    "hessian",
    &[
        pos("f", Ty::Any),
        pos("varlist", Ty::Any),
        opt("constraints", Ty::Any, Lit::EmptyTuple),
        kwonly("bela", Ty::Any, Lit::None),
    ],
    hessian
);
dense_fn!(
    GRAM_SCHMIDT,
    "GramSchmidt",
    &[
        pos("vlist", Ty::Any),
        opt("orthonormal", Ty::Truthy, Lit::Bool(false))
    ],
    gram_schmidt
);

const SELF: Param = pos("self", Ty::Matrix);
const DIRECTION: Param = opt("direction", Ty::Any, Lit::Str("forward"));

matrix_method!(
    PERMUTE,
    "permute",
    &[
        SELF,
        pos("perm", Ty::Any),
        opt("orientation", Ty::Any, Lit::Str("rows")),
        DIRECTION
    ],
    Ty::Matrix,
    permute
);
matrix_method!(
    PERMUTE_COLS,
    "permute_cols",
    &[SELF, pos("swaps", Ty::Any), DIRECTION],
    Ty::Matrix,
    permute_cols
);
matrix_method!(
    PERMUTE_ROWS,
    "permute_rows",
    &[SELF, pos("swaps", Ty::Any), DIRECTION],
    Ty::Matrix,
    permute_rows
);
matrix_method!(
    RREF_RHS,
    "rref_rhs",
    &[SELF, pos("rhs", Ty::Matrix)],
    Ty::Any,
    rref_rhs
);
pub static ORTHOGONALIZE: Op = Op::method(
    "MatrixBase.orthogonalize",
    "sympy.matrices.matrixbase.MatrixBase.orthogonalize",
    "MatrixBase",
    &[
        pos("cls", Ty::Any),
        varargs("vecs", Ty::Matrix),
        kwonly("normalize", Ty::Truthy, Lit::Bool(false)),
        kwonly("rankcheck", Ty::Truthy, Lit::Bool(false)),
    ],
    Ty::Any,
    orthogonalize,
)
.classmethod();

/// `Matrix.<op>(*args, **kwargs)` (the default class).
fn forward(ctx: &Ctx<'_>, op: &'static Op, a: &Args) -> Result<Value> {
    let mut pos = vec![Value::None];
    pos.extend(a.varargs.iter().cloned());
    let kw = a
        .varkw
        .iter()
        .map(|(k, v)| (k.as_str(), v.clone()))
        .collect();
    run_op(ctx, op, pos, kw)
}

fn eye(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    forward(ctx, &EYE, a)
}

fn zeros(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    forward(ctx, &ZEROS, a)
}

fn ones(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    forward(ctx, &ONES, a)
}

/// `diag(*values, strict=True, unpack=False, **kwargs)`.
fn diag(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let mut pos = vec![Value::None];
    pos.extend(a.varargs.iter().cloned());
    let mut kw: Vec<(&str, Value)> = vec![("strict", a.value(1)), ("unpack", a.value(2))];
    kw.extend(a.varkw.iter().map(|(k, v)| (k.as_str(), v.clone())));
    run_op(ctx, &DIAG, pos, kw)
}

/// `jordan_cell(eigenval, n)`: `Matrix.jordan_block(size=n, eigenvalue=eigenval)`.
fn jordan_cell(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    run_op(
        ctx,
        &JORDAN_BLOCK,
        vec![Value::None],
        vec![("size", a.value(1)), ("eigenvalue", a.value(0))],
    )
}

fn matrix_multiply_elementwise(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    call_method(
        ctx,
        &MULTIPLY_ELEMENTWISE,
        a.value(0),
        vec![a.value(1)],
        vec![],
    )
}

fn value_error(msg: String) -> NativeError {
    NativeError::Core(Error::InvalidArgument(msg))
}

/// An exact Python `int` argument (`isinstance(v, int)`, bools included).
fn exact_int(v: &Value) -> Option<i64> {
    match v {
        Value::Int(i) => i.to_i64(),
        Value::Bool(b) => Some(i64::from(*b)),
        _ => None,
    }
}

fn givens(ctx: &Ctx<'_>, i: &Value, j: &Value, theta: Expr, dim: &Value) -> Result<Value> {
    let s = |v: &Value| ctx.host.to_str(v);
    let d = match exact_int(dim) {
        Some(d) if d >= 2 => d,
        _ => {
            return Err(value_error(format!(
                "dim must be an integer biggen than one, got {}.",
                s(dim)?
            )));
        }
    };
    let same_ij = match (i, j) {
        (Value::Expr(x), Value::Expr(y)) => x == y,
        _ => s(i)? == s(j)? && ctx.host.type_name(i) == ctx.host.type_name(j),
    };
    if same_ij || matches!((exact_int(i), exact_int(j)), (Some(x), Some(y)) if x == y) {
        return Err(value_error(format!(
            "i and j must be different, got ({}, {})",
            s(i)?,
            s(j)?
        )));
    }
    let bad = || -> Result<NativeError> {
        Ok(value_error(format!(
            "i and j must be integers between 0 and {}, got i={} and j={}.",
            d - 1,
            s(i)?,
            s(j)?
        )))
    };
    let mut ij = [0usize; 2];
    for (k, v) in [i, j].into_iter().enumerate() {
        match exact_int(v) {
            Some(x) if (0..d).contains(&x) => ij[k] = x as usize,
            _ => return Err(bad()?),
        }
    }
    Ok(same_dense(
        ctx.core
            .matrix_rot_givens(ij[0], ij[1], &theta, d as usize)?,
    ))
}

/// A `Matrix` result (the default class).
fn same_dense(m: Matrix) -> Value {
    super::of(m, MatrixClass::MutableDense)
}

fn rot_givens(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let theta = a.expr(ctx, 2)?;
    givens(ctx, &a.value(0), &a.value(1), theta, &a.value(3))
}

fn rot(ctx: &Ctx<'_>, a: &Args, i: i64, j: i64) -> Result<Value> {
    let theta = a.expr(ctx, 0)?;
    givens(ctx, &Value::int(i), &Value::int(j), theta, &Value::int(3))
}

fn rot_axis1(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    rot(ctx, a, 1, 2)
}

fn rot_axis2(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    rot(ctx, a, 2, 0)
}

fn rot_axis3(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    rot(ctx, a, 0, 1)
}

fn rot_ccw_axis1(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    rot(ctx, a, 2, 1)
}

fn rot_ccw_axis2(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    rot(ctx, a, 0, 2)
}

fn rot_ccw_axis3(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    rot(ctx, a, 1, 0)
}

/// The items of an iterable argument.
fn items(ctx: &Ctx<'_>, v: &Value) -> Result<Vec<Value>> {
    match v {
        Value::List(xs) | Value::Tuple(xs) => Ok(xs.clone()),
        Value::Payload(__matrix) if matrix_owner::values::borrow(&__matrix).is_some() => {
            let m = matrix_owner::values::borrow(&__matrix).expect("matrix reader");
            Ok(m.0.data.iter().cloned().map(Value::Expr).collect())
        }
        v => match ctx.host.iter_items(v, false)? {
            Some(xs) => Ok(xs),
            None => Err(NativeError::Core(Error::Type(format!(
                "'{}' object is not iterable",
                ctx.host.type_name(v)
            )))),
        },
    }
}

fn det_method(ctx: &Ctx<'_>, v: &Value) -> Result<DetMethod> {
    let name = ctx.string(v, "method")?.to_lowercase();
    DetMethod::from_name(&name)
        .ok_or_else(|| value_error(format!("Determinant method '{name}' unrecognized")))
}

/// `wronskian(functions, var, method='bareiss')`.
fn wronskian(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let fs = items(ctx, &a.value(0))?
        .iter()
        .map(|f| ctx.sympify_expr(f))
        .collect::<Result<Vec<_>>>()?;
    let var = a.expr(ctx, 1)?;
    let m = det_method(ctx, &a.value(2))?;
    let core = ctx.core;
    Ok(Value::Expr(
        ctx.detached(|| core.matrix_wronskian(&fs, &var, m))?,
    ))
}

/// `casoratian(seqs, n, zero=True)`.
fn casoratian(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let seqs = items(ctx, &a.value(0))?
        .iter()
        .map(|f| ctx.sympify_expr(f))
        .collect::<Result<Vec<_>>>()?;
    let n = a.expr(ctx, 1)?;
    let zero = a.truthy(ctx, 2)?;
    let core = ctx.core;
    Ok(Value::Expr(
        ctx.detached(|| core.matrix_casoratian(&seqs, &n, zero))?,
    ))
}

/// `hessian(f, varlist, constraints=())`.
fn hessian(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let fewest = crate::ops::matrices::minimize::operations(ctx, &a.value(3))?;
    let varlist = a.value(1);
    let vars: Vec<Value> = if super::is_matrix_base(ctx, &varlist) {
        let m = matrix_of(ctx, &varlist)?;
        if m.rows != 1 && m.cols != 1 {
            return Err(crate::error::transport(MatrixError::Shape(
                "`varlist` must be a column or row vector.".into(),
            )));
        }
        m.data.iter().cloned().map(Value::Expr).collect()
    } else {
        match &varlist {
            Value::List(xs) | Value::Tuple(xs) => xs.clone(),
            v => match ctx.host.iter_items(v, true)? {
                Some(xs) if !matches!(v, Value::Str(_)) => xs,
                _ => {
                    return Err(value_error(
                        "Improper variable list in hessian function".into(),
                    ));
                }
            },
        }
    };
    if vars.is_empty() {
        return Err(crate::error::transport(MatrixError::Shape(
            "`len(varlist)` must not be zero.".into(),
        )));
    }
    let f = a.value(0);
    let cs = items(ctx, &a.value(2))?;
    let mut exprs = Vec::with_capacity(cs.len() + 1);
    for g in std::iter::once(&f).chain(cs.iter()) {
        match g {
            Value::Expr(e) => exprs.push(e.clone()),
            // `getattr(g, 'diff')`
            _ => {
                return Err(NativeError::Core(Error::Attribute(format!(
                    "'{}' object has no attribute 'diff'",
                    ctx.host.type_name(g)
                ))));
            }
        }
    }
    let vars = vars
        .iter()
        .map(|v| ctx.convert(v))
        .collect::<Result<Vec<_>>>()?;
    let core = ctx.core;
    let mut r = ctx.detached(|| core.matrix_hessian(&exprs[0], &vars, &exprs[1..]))?;
    if fewest {
        let choose = || bela_codegen::fewest_operations::hessian(core, r, &exprs[0], &vars);
        r = ctx.detached(choose)?;
    }
    Ok(same_dense(r))
}

/// `MatrixBase.orthogonalize(*vecs, normalize=False, rankcheck=False)`.
fn orthogonalize(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let vecs = a
        .varargs
        .iter()
        .map(|v| matrix_of(ctx, v))
        .collect::<Result<Vec<_>>>()?;
    let (normalize, rankcheck) = (a.truthy(ctx, 2)?, a.truthy(ctx, 3)?);
    let core = ctx.core;
    let r = ctx.detached(|| core.matrix_orthogonalize(&vecs, normalize, rankcheck))?;
    let cls = a.value(0);
    Ok(Value::List(
        r.into_iter()
            .map(|v| ctx.host.class_matrix(core, &cls, v))
            .collect::<Result<_>>()?,
    ))
}

/// `GramSchmidt(vlist, orthonormal=False)`.
fn gram_schmidt(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let mut pos = vec![Value::None];
    pos.extend(items(ctx, &a.value(0))?);
    run_op(
        ctx,
        &ORTHOGONALIZE,
        pos,
        vec![("normalize", a.value(1)), ("rankcheck", Value::Bool(true))],
    )
}

fn type_error(msg: String) -> NativeError {
    NativeError::Core(Error::Type(msg))
}

/// `M.permute(perm, orientation='rows', direction='forward')`.
fn permute_with(
    ctx: &Ctx<'_>,
    s: &Value,
    perm: &Value,
    orientation: &Value,
    direction: &Value,
) -> Result<Value> {
    let m = ctx.host.matrix(s)?;
    let mut direction = ctx.host.to_str(direction)?;
    if direction == "forwards" {
        direction = "forward".into();
    } else if direction == "backwards" {
        direction = "backward".into();
    }
    let mut orientation = ctx.host.to_str(orientation)?;
    if orientation == "columns" {
        orientation = "cols".into();
    }
    if direction != "forward" && direction != "backward" {
        return Err(type_error(format!(
            "direction='{direction}' is an invalid kwarg. Try 'forward' or 'backward'"
        )));
    }
    if orientation != "rows" && orientation != "cols" {
        return Err(type_error(format!(
            "orientation='{orientation}' is an invalid kwarg. Try 'rows' or 'cols'"
        )));
    }
    let list = match perm {
        Value::List(xs) | Value::Tuple(xs) => xs.clone(),
        v => match ctx.host.iter_items(v, false)? {
            Some(xs) => xs,
            None => {
                return Err(value_error(format!(
                    "{} must be a list, a list of lists, or a SymPy permutation object.",
                    ctx.host.to_str(v)?
                )));
            }
        },
    };
    let seq = |v: &Value| -> Result<Option<Vec<Value>>> {
        Ok(match v {
            Value::List(xs) | Value::Tuple(xs) => Some(xs.clone()),
            Value::Foreign(_) => ctx.host.iter_items(v, true)?,
            _ => None,
        })
    };
    let first = match list.first() {
        Some(f) => seq(f)?,
        None => None,
    };
    let cycles = first.is_some();
    let groups = if cycles {
        list.iter()
            .map(|cycle| seq(cycle).map(Option::unwrap_or_default))
            .collect::<Result<Vec<_>>>()?
    } else {
        vec![list]
    };
    let rows = orientation == "rows";
    let max_index = if rows { m.rows } else { m.cols };
    let zero = Value::int(0);
    let bound = Value::int_u64(max_index as u64);
    // The bounds test precedes construction of the integer permutation.
    // Infinity is out of range; an undecidable comparison is a TypeError.
    for index in groups.iter().flatten() {
        if !ctx.host.compare("<=", &zero, index)? || !ctx.host.compare("<=", index, &bound)? {
            return Err(Error::Index("`swap` indices out of range.".into()).into());
        }
    }
    let perm = groups
        .iter()
        .map(|group| group.iter().map(|index| as_int(ctx, index)).collect())
        .collect::<Result<Vec<Vec<i64>>>>()?;
    let mapping =
        bela_core::matrix_data::permutation_map(&perm, cycles, direction == "forward", max_index)?;
    Ok(same(m.permuted(&mapping, rows)?))
}

fn permute(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    permute_with(ctx, &a.value(0), &a.value(1), &a.value(2), &a.value(3))
}

fn permute_cols(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    permute_with(
        ctx,
        &a.value(0),
        &a.value(1),
        &Value::str("cols"),
        &a.value(2),
    )
}

fn permute_rows(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    permute_with(
        ctx,
        &a.value(0),
        &a.value(1),
        &Value::str("rows"),
        &a.value(2),
    )
}

/// `M.rref_rhs(rhs)`: the reduced `[M | I | rhs]` split into its left
/// and right parts.
fn rref_rhs(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let s = a.value(0);
    let m = ctx.host.matrix(&s)?;
    let rhs = ctx.host.matrix(&a.value(1))?;
    if rhs.rows != m.rows {
        return Err(crate::error::transport(MatrixError::Shape(
            "`self` and `rhs` must have the same number of rows.".into(),
        )));
    }
    let core = ctx.core;
    let n = m.rows;
    let width = m.cols + n + rhs.cols;
    let mut data = Vec::with_capacity(n * width);
    for i in 0..n {
        data.extend((0..m.cols).map(|j| m.get(i, j).clone()));
        data.extend((0..n).map(|j| if i == j { core.one() } else { core.zero() }));
        data.extend((0..rhs.cols).map(|j| rhs.get(i, j).clone()));
    }
    let big = Matrix::new(n, width, data);
    let mut p = CallbackPolicy::new(ctx, Value::Builtin("_iszero"), Value::Bool(false));
    let (r, _) = p.run(|core, p| core.matrix_rref_with(&big, true, p))?;
    let rational = big.data.iter().all(|e| {
        matches!(
            e.as_number(),
            Some(Number::Integer(_) | Number::Rational(_))
        )
    });
    let class = if rational && ctx.host.matrix_domain_rep(&s)? {
        MatrixClass::MutableDense
    } else {
        MatrixClass::Receiver
    };
    let pick = |c0: usize, c1: usize| {
        Matrix::new(
            n,
            c1 - c0,
            (0..n)
                .flat_map(|i| (c0..c1).map(move |j| (i, j)))
                .map(|(i, j)| r.get(i, j).clone())
                .collect(),
        )
    };
    Ok(Value::Tuple(vec![
        super::of(pick(0, m.cols), class),
        super::of(pick(width - rhs.cols, width), class),
    ]))
}
