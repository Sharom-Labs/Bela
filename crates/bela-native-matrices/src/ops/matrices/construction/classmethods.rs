//! The `MatrixBase` class methods that construct matrices: `eye`,
//! `zeros`, `ones`, `diag`, `jordan_block`, `wilkinson`, `companion` and
//! `irregular`. The receiver is a class (`Matrix.eye(3)`), or the class
//! given as the `cls` keyword; the result takes it through the host
//! ([`Host::class_matrix`](crate::Host::class_matrix)). C has one matrix
//! kind and passes any value as the class.
#[allow(unused_imports)]
use bela_native_matrix_support::MatrixHost as _;
#[allow(unused_imports)]
use bela_native_polys::{CtxPolysExt as _, HostPolysExt as _, ValueExt as _};
use bela_polytools::prelude::PolyApiRepresentationContext as _;
#[allow(unused_imports)]
use bela_polytools::prelude::*;

use bela_core::matrix_data::Matrix;
use bela_core::matrix_data::MatrixError;
use bela_core::{Error, Expr};

use super::shape::as_int;
use crate::bind::Args;
use crate::context::Ctx;
use crate::error::{NativeError, Result};
use crate::op::{Kernel, Lit, Op, Param, Ty, kwonly, opt, pos, varargs, varkw};
use crate::value::Value;

const fn classmethod(
    name: &'static str,
    sympy: &'static str,
    params: &'static [Param],
    k: Kernel,
) -> Op {
    Op::method(name, sympy, "MatrixBase", params, Ty::Matrix, k).classmethod()
}

macro_rules! matrix_classmethod {
    ($stat:ident, $name:literal, $params:expr, $kernel:ident) => {
        pub static $stat: Op = classmethod(
            concat!("MatrixBase.", $name),
            concat!("sympy.matrices.matrixbase.MatrixBase.", $name),
            $params,
            $kernel,
        );
    };
}

const KLS: Param = pos("kls", Ty::Any);

matrix_classmethod!(
    EYE,
    "eye",
    &[
        KLS,
        pos("rows", Ty::Any),
        opt("cols", Ty::Any, Lit::None),
        varkw("kwargs")
    ],
    eye
);
matrix_classmethod!(
    ZEROS,
    "zeros",
    &[
        KLS,
        pos("rows", Ty::Any),
        opt("cols", Ty::Any, Lit::None),
        varkw("kwargs")
    ],
    zeros
);
matrix_classmethod!(
    ONES,
    "ones",
    &[
        KLS,
        pos("rows", Ty::Any),
        opt("cols", Ty::Any, Lit::None),
        varkw("kwargs")
    ],
    ones
);
matrix_classmethod!(
    DIAG,
    "diag",
    &[
        KLS,
        varargs("args", Ty::Any),
        kwonly("strict", Ty::Truthy, Lit::Bool(false)),
        kwonly("unpack", Ty::Truthy, Lit::Bool(true)),
        kwonly("rows", Ty::Any, Lit::None),
        kwonly("cols", Ty::Any, Lit::None),
        varkw("kwargs"),
    ],
    diag
);
matrix_classmethod!(
    JORDAN_BLOCK,
    "jordan_block",
    &[
        KLS,
        opt("size", Ty::Any, Lit::None),
        opt("eigenvalue", Ty::Any, Lit::None),
        kwonly("band", Ty::Any, Lit::Str("upper")),
        varkw("kwargs"),
    ],
    jordan_block
);
matrix_classmethod!(
    WILKINSON,
    "wilkinson",
    &[KLS, pos("n", Ty::Any), varkw("kwargs")],
    wilkinson
);
matrix_classmethod!(
    COMPANION,
    "companion",
    &[KLS, pos("poly", Ty::Any)],
    companion
);
matrix_classmethod!(
    IRREGULAR,
    "irregular",
    &[
        pos("cls", Ty::Any),
        pos("ntop", Ty::Any),
        varargs("matrices", Ty::Any),
        varkw("kwargs")
    ],
    irregular
);

/// `kwargs.get('cls', kls)`.
fn klass(a: &Args) -> Value {
    a.varkw
        .iter()
        .find(|(k, _)| k == "cls")
        .map_or_else(|| a.value(0), |(_, v)| v.clone())
}

fn out(ctx: &Ctx<'_>, a: &Args, m: Matrix) -> Result<Value> {
    ctx.host.class_matrix(ctx.core, &klass(a), m)
}

fn value_error(msg: String) -> NativeError {
    NativeError::Core(Error::InvalidArgument(msg))
}

fn negative(rows: i64, cols: i64) -> NativeError {
    value_error(format!(
        "Cannot create a {rows} x {cols} matrix. Both dimensions must be positive"
    ))
}

/// Whether a size argument is negative (`rows < 0`), for a number.
fn is_negative(ctx: &Ctx<'_>, v: &Value) -> Result<bool> {
    Ok(match v {
        Value::Int(i) => i.is_negative(),
        Value::Bool(_) => false,
        Value::Float(x) => *x < 0.0,
        Value::Expr(e) => match bela_core::assume::ask(e, bela_core::assume::Fact::Negative) {
            Some(b) => b,
            None if e.as_number().is_some() => false,
            None => {
                return Err(NativeError::Core(Error::Type(format!(
                    "cannot determine truth value of Relational: {} < 0",
                    bela_core::display::to_str_checked(e)?
                ))));
            }
        },
        Value::Str(_) => {
            return Err(NativeError::Core(Error::Type(
                "'<' not supported between instances of 'str' and 'int'".into(),
            )));
        }
        _ => {
            let _ = ctx;
            false
        }
    })
}

/// `M.eye/zeros/ones(rows, cols=None)` (`kind`).
fn fill(ctx: &Ctx<'_>, a: &Args, kind: &str) -> Result<Value> {
    let rows = a.value(1);
    let cols = match a.value(2) {
        Value::None => rows.clone(),
        c => c,
    };
    if kind != "ones" && (is_negative(ctx, &rows)? || is_negative(ctx, &cols)?) {
        return Err(value_error(format!(
            "Cannot create a {} x {} matrix. Both dimensions must be positive",
            ctx.host.to_str(&rows)?,
            ctx.host.to_str(&cols)?
        )));
    }
    let (r, c) = (as_int(ctx, &rows)?, as_int(ctx, &cols)?);
    if r < 0 || c < 0 {
        return Err(negative(r, c));
    }
    let (r, c) = (r as usize, c as usize);
    let core = ctx.core;
    let m = super::build(r, c, |i, j| {
        Ok(match kind {
            "ones" => core.one(),
            "eye" if i == j => core.one(),
            _ => core.zero(),
        })
    })?;
    out(ctx, a, m)
}

fn eye(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    fill(ctx, a, "eye")
}

fn zeros(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    fill(ctx, a, "zeros")
}

fn ones(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    fill(ctx, a, "ones")
}

/// SymPy's `is_sequence`: the items of a list, tuple or other sequence.
pub fn sequence_items(ctx: &Ctx<'_>, v: &Value) -> Result<Option<Vec<Value>>> {
    Ok(match v {
        Value::List(xs) | Value::Tuple(xs) => Some(xs.clone()),
        Value::Foreign(_) if !ctx.host.is_explicit_matrix(v) => ctx.host.iter_items(v, true)?,
        _ => None,
    })
}

fn is_matrix(ctx: &Ctx<'_>, v: &Value) -> bool {
    super::is_matrix_base(ctx, v)
}

/// `Matrix(m)` of a list: its shape and rows (a flat list is a column).
fn dense_rows(ctx: &Ctx<'_>, items: &[Value]) -> Result<(usize, usize, Vec<Vec<Value>>)> {
    let rows: Vec<Option<Vec<Value>>> = items
        .iter()
        .map(|x| sequence_items(ctx, x))
        .collect::<Result<_>>()?;
    if rows.iter().all(Option::is_none) {
        let n = items.len();
        return Ok((
            n,
            usize::from(n > 0),
            items.iter().map(|x| vec![x.clone()]).collect(),
        ));
    }
    if rows.iter().any(Option::is_none) {
        return Err(value_error("expecting list of lists".into()));
    }
    let grid: Vec<Vec<Value>> = rows.into_iter().flatten().collect();
    let c = grid.first().map_or(0, Vec::len);
    if grid.iter().any(|r| r.len() != c) {
        return Err(value_error("mismatched dimensions".into()));
    }
    Ok((grid.len(), c, grid))
}

/// `SparseMatrix._handle_creation_inputs(m)` of a (possibly ragged)
/// list of rows: the shape and the nonzero entries.
#[allow(clippy::type_complexity)]
pub fn sparse_rows(
    ctx: &Ctx<'_>,
    items: &[Value],
) -> Result<(usize, usize, Vec<((usize, usize), Expr)>)> {
    let rows = items.len();
    let seqs: Vec<Option<Vec<Value>>> = items
        .iter()
        .map(|x| sequence_items(ctx, x))
        .collect::<Result<_>>()?;
    let mut smat = vec![];
    if seqs.iter().all(Option::is_none) {
        for (i, v) in items.iter().enumerate() {
            let e = ctx.sympify_expr(v)?;
            if !e.is_zero() {
                smat.push(((i, 0), e));
            }
        }
        return Ok((rows, usize::from(rows > 0), smat));
    }
    let mut cols = 0;
    for (i, (r, x)) in seqs.into_iter().zip(items).enumerate() {
        let vals = r.unwrap_or_else(|| vec![x.clone()]);
        cols = cols.max(vals.len());
        for (j, v) in vals.iter().enumerate() {
            let e = ctx.sympify_expr(v)?;
            if !e.is_zero() {
                smat.push(((i, j), e));
            }
        }
    }
    Ok((rows, cols, smat))
}

/// `M.diag(*args, strict=False, unpack=True, rows=None, cols=None)`.
fn diag(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let strict = a.truthy(ctx, 2)?;
    let unpack = a.truthy(ctx, 3)?;
    let mut items = a.varargs.clone();
    if unpack
        && items.len() == 1
        && !is_matrix(ctx, &items[0])
        && let Some(xs) = sequence_items(ctx, &items[0])?
    {
        items = xs;
    }
    let mut entries: Vec<((usize, usize), Expr)> = vec![];
    let mut put = |k: (usize, usize), v: Expr| match entries.iter_mut().find(|(e, _)| *e == k) {
        Some(e) => e.1 = v,
        None => entries.push((k, v)),
    };
    let (mut rmax, mut cmax) = (0usize, 0usize);
    for m in &items {
        let (r, c, grid): (usize, usize, Vec<Vec<Expr>>) = if let Value::List(xs) = m {
            if strict {
                let (r, c, grid) = dense_rows(ctx, xs)?;
                let grid = grid
                    .iter()
                    .map(|row| row.iter().map(|x| ctx.sympify_expr(x)).collect())
                    .collect::<Result<_>>()?;
                (r, c, grid)
            } else {
                let (r, c, smat) = sparse_rows(ctx, xs)?;
                for ((i, j), v) in smat {
                    put((i + rmax, j + cmax), v);
                }
                (r, c, vec![])
            }
        } else if is_matrix(ctx, m) {
            let mm = super::matrix_of(ctx, m)?;
            let grid = (0..mm.rows)
                .map(|i| (0..mm.cols).map(|j| mm.get(i, j).clone()).collect())
                .collect();
            (mm.rows, mm.cols, grid)
        } else {
            put((rmax, cmax), ctx.sympify_expr(m)?);
            rmax += 1;
            cmax += 1;
            continue;
        };
        for (i, row) in grid.into_iter().enumerate() {
            for (j, v) in row.into_iter().enumerate() {
                put((i + rmax, j + cmax), v);
            }
        }
        rmax += r;
        cmax += c;
    }
    let size = |v: &Value| -> Result<usize> {
        let n = ctx.index(v, "rows")?;
        usize::try_from(n).map_err(|_| negative(n, n))
    };
    let (rows, cols) = match (a.value(4), a.value(5)) {
        (Value::None, Value::None) => (rmax, cmax),
        (Value::None, c) => {
            let c = size(&c)?;
            (c, c)
        }
        (r, Value::None) => {
            let r = size(&r)?;
            (r, r)
        }
        (r, c) => (size(&r)?, size(&c)?),
    };
    if rows < rmax || cols < cmax {
        return Err(value_error(format!(
            "\nThe constructed matrix is {rmax} x {cmax} but a size of {rows} x {cols} was specified."
        )));
    }
    let core = ctx.core;
    let mut flat = vec![core.zero(); bela_core::matrix_data::entry_count(rows, cols)?];
    for ((i, j), v) in entries {
        if i < rows && j < cols {
            flat[i * cols + j] = v;
        }
    }
    out(ctx, a, Matrix::new(rows, cols, flat))
}

/// `M.jordan_block(size=None, eigenvalue=None, *, band='upper',
/// **kwargs)` (`eigenval` is an alias of `eigenvalue`).
fn jordan_block(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let eigenvalue = a.value(2);
    let eigenval = a
        .varkw
        .iter()
        .find(|(k, _)| k == "eigenval")
        .map_or(Value::None, |(_, v)| v.clone());
    let value = match (&eigenvalue, &eigenval) {
        (Value::None, Value::None) => {
            return Err(value_error("Must supply an eigenvalue".into()));
        }
        (Value::None, v) | (v, Value::None) => v.clone(),
        (x, y) => {
            if ctx.sympify_expr(x)? != ctx.sympify_expr(y)? {
                return Err(value_error(format!(
                    "Inconsistent values are given: 'eigenval'={}, 'eigenvalue'={}",
                    ctx.host.to_str(y)?,
                    ctx.host.to_str(x)?
                )));
            }
            y.clone()
        }
    };
    let size = a.value(1);
    if size.is_none() {
        return Err(value_error("Must supply a matrix size".into()));
    }
    let n = as_int(ctx, &size)?;
    let n = usize::try_from(n).map_err(|_| negative(n, n))?;
    let value = ctx.sympify_expr(&value)?;
    let lower = ctx.string_value(&a.value(3)).as_deref() == Some("lower");
    let core = ctx.core;
    let mut flat = vec![core.zero(); n * n];
    for i in 0..n {
        flat[i * n + i] = value.clone();
        if i + 1 < n {
            let k = if lower {
                (i + 1) * n + i
            } else {
                i * n + i + 1
            };
            flat[k] = core.one();
        }
    }
    let klass = a
        .varkw
        .iter()
        .find(|(k, _)| k == "cls")
        .map_or_else(|| a.value(0), |(_, v)| v.clone());
    ctx.host.class_matrix(core, &klass, Matrix::new(n, n, flat))
}

/// `M.wilkinson(n)`: `(W-, W+)`.
fn wilkinson(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let n = as_int(ctx, &a.value(1))?;
    let size = usize::try_from(2 * n + 1).map_err(|_| negative(2 * n + 1, 2 * n + 1))?;
    let core = ctx.core;
    let build = |abs: bool| {
        super::build(size, size, |i, j| {
            Ok(if i == j {
                let d = i as i64 - n;
                core.integer(if abs { d.abs() } else { d })
            } else if i + 1 == j || j + 1 == i {
                core.one()
            } else {
                core.zero()
            })
        })
    };
    Ok(Value::Tuple(vec![
        out(ctx, a, build(false)?)?,
        out(ctx, a, build(true)?)?,
    ]))
}

/// `M.companion(poly)`: the companion matrix of a monic univariate poly.
fn companion(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let v = a.value(1);
    let shown = |p: &Value| -> Result<String> { ctx.host.to_str(p) };
    // A `Poly` (C passes the `Poly` expression).
    let Some((poly, _)) = ctx.poly_of(&v)? else {
        let e = ctx.convert(&v)?;
        return Err(value_error(format!(
            "{} must be a Poly instance.",
            bela_core::display::to_str_checked(&e)?
        )));
    };
    let core = ctx.core;
    let poly = &poly;
    if core.poly_lc(poly) != core.one() {
        return Err(value_error(format!(
            "{} must be a monic polynomial.",
            shown(&v)?
        )));
    }
    if poly.gens.len() != 1 {
        return Err(value_error(format!(
            "{} must be a univariate polynomial.",
            shown(&v)?
        )));
    }
    let size = core.poly_degree(poly, 0).unwrap_or(-1);
    if size < 1 {
        return Err(value_error(format!(
            "{} must have degree not less than 1.",
            shown(&v)?
        )));
    }
    let size = size as usize;
    let coeffs = core.poly_all_coeffs(poly)?;
    let m = super::build(size, size, |i, j| {
        Ok(if j == size - 1 {
            core.neg(&coeffs[coeffs.len() - 1 - i])?
        } else if i == j + 1 {
            core.one()
        } else {
            core.zero()
        })
    })?;
    ctx.host.class_matrix(core, &a.value(0), m)
}

/// `M.irregular(ntop, *matrices)`.
fn irregular(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let ntop = as_int(ctx, &a.value(1))?;
    let mats = a
        .varargs
        .iter()
        .map(|m| super::matrix_of(ctx, m))
        .collect::<Result<Vec<_>>>()?;
    let mut queue: std::collections::VecDeque<usize> = (0..mats.len()).collect();
    let mut dat: Vec<i64> = mats.iter().map(|m| m.rows as i64).collect();
    let mut active = vec![];
    for _ in 0..ntop {
        active.push(
            queue
                .pop_front()
                .ok_or_else(|| NativeError::Core(Error::Index("pop from empty list".into())))?,
        );
    }
    let cols: usize = active.iter().map(|&i| mats[i].cols).sum();
    let mut rows: Vec<Expr> = vec![];
    let mut nrows = 0;
    while dat.iter().any(|d| *d != 0) {
        if active.is_empty() {
            return Err(value_error("at least one matrix must be at the top".into()));
        }
        let mut r = vec![];
        for slot in active.iter_mut() {
            let j = *slot;
            let m = &mats[j];
            // `b[j][-dat[j], :]`
            let idx = -dat[j];
            let row = if idx < 0 { m.rows as i64 + idx } else { idx };
            if row < 0 || row >= m.rows as i64 {
                return Err(crate::error::transport(MatrixError::Index(
                    "Index out of range".into(),
                )));
            }
            r.extend((0..m.cols).map(|k| m.get(row as usize, k).clone()));
            dat[j] -= 1;
            if dat[j] == 0
                && let Some(next) = queue.pop_front()
            {
                *slot = next;
            }
        }
        if r.len() != cols {
            return Err(value_error(
                "\nMatrices provided do not appear to fill the space completely.".into(),
            ));
        }
        rows.extend(r);
        nrows += 1;
    }
    ctx.host
        .class_matrix(ctx.core, &a.value(0), Matrix::new(nrows, cols, rows))
}
