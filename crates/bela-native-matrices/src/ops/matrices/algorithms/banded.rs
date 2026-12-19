//! `banded([rows, [cols,]] {k: band})` (`sympy.matrices.sparsetools`): a
//! `SparseMatrix` with each value, sequence, matrix or function of the
//! index along the diagonal `k` (above the main one for `k > 0`).
//!
//! The engine replays SymPy's steps: the first pass places scalars,
//! matrices (a sequence is `SparseMatrix(seq)`) and a placeholder `Dummy`
//! where a constant or function band starts; `SparseMatrix(None, smat)`
//! expands the blocks (with its collision check) and sizes the matrix;
//! the constant and function bands then fill their diagonals.
#[allow(unused_imports)]
use bela_native_matrix_support as matrix_owner;

use std::sync::Arc;

use bela_core::matrix_data::Matrix;
use bela_core::{Error, Expr};

use crate::bind::Args;
use crate::context::{Ctx, Items};
use crate::error::{NativeError, Result};
use crate::op::{Op, Ty, varargs, varkw};
use crate::{MatrixClass, Value};

fn unrecognized() -> NativeError {
    NativeError::Core(Error::Type(
        // `filldedent` of SymPy's message, wrapped as it wraps it.
        "\nunrecognized input to banded:             expecting [[row,] col,]\n{int: value}".into(),
    ))
}

fn value_error(m: String) -> NativeError {
    NativeError::Core(Error::InvalidArgument(m))
}

/// SymPy's `as_int(v)` (an integer value, not a bool's class check), with
/// banded's `TypeError` for anything else.
fn as_int(ctx: &Ctx<'_>, v: &Value) -> Result<i64> {
    match v {
        Value::Int(i) => i.to_i64().ok_or_else(unrecognized),
        Value::Bool(b) => Ok(i64::from(*b)),
        Value::Expr(e) => match e.as_number() {
            Some(bela_core::Number::Integer(i)) => i.to_i64().ok_or_else(unrecognized),
            _ => Err(unrecognized()),
        },
        Value::Foreign(_) => ctx
            .host
            .int(v)
            .ok()
            .and_then(|i| i.to_i64())
            .ok_or_else(unrecognized),
        _ => Err(unrecognized()),
    }
}

/// The `(key, value)` items of a `dict` or SymPy `Dict` argument.
fn bands(ctx: &Ctx<'_>, v: &Value) -> Result<Option<Vec<(Value, Value)>>> {
    if let Value::Expr(e) = v
        && let bela_core::Node::Opaque(c, args) = e.node()
        && c.name() == "Dict"
    {
        // A `Dict`'s args are its `(key, value)` tuples.
        let mut out = vec![];
        for kv in args.iter() {
            if let [k, x] = kv.args() {
                out.push((Value::Expr(k.clone()), Value::Expr(x.clone())));
            }
        }
        return Ok(Some(out));
    }
    Ok(match v {
        Value::Dict(kv) => Some(kv.clone()),
        Value::Foreign(_) => match ctx.items(v)? {
            Some(Items::Mapping(kv)) => Some(kv),
            _ => None,
        },
        _ => None,
    })
}

/// The start `(row, col)` of the diagonal `d`.
fn rc(d: i64) -> (i64, i64) {
    if d < 0 { (-d, 0) } else { (0, d) }
}

/// A value of the first pass: an entry, a block, or the placeholder.
#[derive(Clone)]
enum Cell {
    Entry(Value),
    Block(Arc<Matrix>),
    Pending,
}

/// `SparseMatrix(seq)` of a sequence (or matrix) band item.
fn sparse_of(ctx: &Ctx<'_>, v: &Value) -> Result<Matrix> {
    if super::is_matrix_base(ctx, v) {
        return super::matrix_of(ctx, v);
    }
    let items = super::classmethods::sequence_items(ctx, v)?.unwrap_or_default();
    let (rows, cols, smat) = super::classmethods::sparse_rows(ctx, &items)?;
    let zero = ctx.core.zero();
    let mut m = Matrix::new(rows, cols, vec![zero; rows * cols]);
    for ((i, j), e) in smat {
        m.data[i * cols + j] = e;
    }
    Ok(m)
}

/// Whether a band item is a sequence (`is_sequence`): a list, tuple, host
/// sequence or explicit matrix.
fn is_sequence(ctx: &Ctx<'_>, v: &Value) -> Result<bool> {
    Ok(super::is_matrix_base(ctx, v) || super::classmethods::sequence_items(ctx, v)?.is_some())
}

/// The sparse matrix's entries, in insertion order.
struct Dok {
    keys: Vec<(i64, i64)>,
    vals: Vec<Expr>,
}

impl Dok {
    fn get(&self, k: (i64, i64)) -> Option<&Expr> {
        self.keys
            .iter()
            .position(|x| *x == k)
            .map(|i| &self.vals[i])
    }

    fn set(&mut self, k: (i64, i64), v: Expr) {
        match self.keys.iter().position(|x| *x == k) {
            Some(i) => self.vals[i] = v,
            None => {
                self.keys.push(k);
                self.vals.push(v);
            }
        }
    }
}

fn banded(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let args = &a.varargs;
    let kw = |name: &str| -> Option<Value> {
        a.varkw
            .iter()
            .find(|(k, _)| k == name)
            .map(|(_, v)| v.clone())
            .filter(|v| !v.is_none())
    };
    if !(1..=3).contains(&args.len()) {
        return Err(unrecognized());
    }
    let items = bands(ctx, &args[args.len() - 1])?.ok_or_else(unrecognized)?;
    let (mut rows, mut cols) = match args.len() {
        1 => (
            kw("rows").map(|r| as_int(ctx, &r)).transpose()?,
            kw("cols").map(|c| as_int(ctx, &c)).transpose()?,
        ),
        2 => {
            let r = as_int(ctx, &args[0])?;
            (Some(r), Some(r))
        }
        _ => (Some(as_int(ctx, &args[0])?), Some(as_int(ctx, &args[1])?)),
    };
    let items = items
        .into_iter()
        .map(|(k, v)| Ok((as_int(ctx, &k)?, v)))
        .collect::<Result<Vec<_>>>()?;

    // First pass: `smat` as a dict in insertion order.
    let mut smat: Vec<((i64, i64), Cell)> = vec![];
    let mut put = |k: (i64, i64), c: Cell| match smat.iter_mut().find(|(x, _)| *x == k) {
        Some(e) => e.1 = c,
        None => smat.push((k, c)),
    };
    let mut undone = vec![];
    for (d, v) in &items {
        let (mut r, mut c) = rc(*d);
        if let Value::List(xs) | Value::Tuple(xs) = v {
            let mut extra = 0;
            for (i, vi) in xs.iter().enumerate() {
                let i = i as i64 + extra;
                if is_sequence(ctx, vi)? {
                    let m = sparse_of(ctx, vi)?;
                    extra += m.rows.min(m.cols) as i64 - 1;
                    put((r + i, c + i), Cell::Block(Arc::new(m)));
                } else {
                    put((r + i, c + i), Cell::Entry(vi.clone()));
                }
            }
        } else if is_sequence(ctx, v)? {
            let m = sparse_of(ctx, v)?;
            let (rv, cv) = (m.rows as i64, m.cols as i64);
            let divmod = |n: i64, d: i64| -> Result<(i64, i64)> {
                if d == 0 {
                    return Err(NativeError::Core(Error::ZeroDivision(
                        "integer division or modulo by zero".into(),
                    )));
                }
                Ok((n.div_euclid(d), n.rem_euclid(d)))
            };
            let (times, x) = match (rows.filter(|&r| r != 0), cols.filter(|&c| c != 0)) {
                (Some(rs), Some(cs)) => {
                    let (nr, xr) = divmod(rs - r, rv)?;
                    let (nc, xc) = divmod(cs - c, cv)?;
                    (nr.min(nc), if xr != 0 { xr } else { xc })
                }
                (Some(rs), None) => divmod(rs - r, rv)?,
                (None, Some(cs)) => divmod(cs - c, cv)?,
                (None, None) => (1, 0),
            };
            if x != 0 {
                return Err(value_error(
                    "\nsequence does not fit an integral number of times in the matrix".into(),
                ));
            }
            let j = rv.min(cv);
            let m = Arc::new(m);
            for _ in 0..times {
                put((r, c), Cell::Block(m.clone()));
                r += j;
                c += j;
            }
        } else if ctx.truthy(v)? {
            put((r, c), Cell::Pending);
            undone.push((*d, v.clone()));
        }
    }

    // `SparseMatrix(None, smat)`: expand the blocks, keep nonzero entries.
    let tba = ctx.core.dummy(None, &[], None)?;
    let mut dok = Dok {
        keys: vec![],
        vals: vec![],
    };
    let update = |dok: &mut Dok, k: (i64, i64), v: Expr| -> Result<()> {
        if !ctx.truthy(&Value::Expr(v.clone()))? {
            return Ok(());
        }
        if let Some(old) = dok.get(k)
            && *old != v
        {
            return Err(value_error(format!(
                "There is a collision at ({}, {}) for {} and {}.",
                k.0,
                k.1,
                bela_core::display::to_str_checked(&v)?,
                bela_core::display::to_str_checked(old)?
            )));
        }
        dok.set(k, v);
        Ok(())
    };
    for ((r, c), cell) in &smat {
        match cell {
            Cell::Block(m) => {
                for i in 0..m.rows {
                    for j in 0..m.cols {
                        let e = m.get(i, j);
                        if !e.is_zero() {
                            update(&mut dok, (r + i as i64, c + j as i64), e.clone())?;
                        }
                    }
                }
            }
            Cell::Entry(v) => update(&mut dok, (*r, *c), ctx.sympify_expr(v)?)?,
            Cell::Pending => update(&mut dok, (*r, *c), tba.clone())?,
        }
    }
    let (srows, scols) = if dok.keys.is_empty() {
        (0, 0)
    } else {
        (
            dok.keys.iter().map(|k| k.0).max().unwrap_or(0) + 1,
            dok.keys.iter().map(|k| k.1).max().unwrap_or(0) + 1,
        )
    };
    if let Some(r) = rows.filter(|&r| r < srows) {
        return Err(value_error(format!("Designated rows {r} < needed {srows}")));
    }
    if let Some(c) = cols.filter(|&c| c < scols) {
        return Err(value_error(format!("Designated cols {c} < needed {scols}")));
    }
    match (rows, cols) {
        (None, None) => (rows, cols) = (Some(srows), Some(scols)),
        (Some(r), None) => cols = Some(r.max(scols)),
        (None, Some(c)) => rows = Some(c.max(srows)),
        _ => {}
    }
    let (rows, cols) = (rows.unwrap_or(0), cols.unwrap_or(0));

    // The constant and function bands.
    for (d, vi) in undone {
        let (r, c) = rc(d);
        let is_fn = ctx.host.is_callable(&vi);
        let mut i = 0;
        while r + i < rows && c + i < cols {
            let v = if is_fn {
                ctx.call_value(&vi, vec![Value::int(i)])?
            } else {
                vi.clone()
            };
            if ctx.truthy(&v)? {
                let v = ctx.sympify_expr(&v)?;
                let k = (r + i, c + i);
                if let Some(old) = dok.get(k)
                    && *old != tba
                    && *old != v
                {
                    return Err(value_error(format!("collision at ({}, {})", k.0, k.1)));
                }
                dok.set(k, v);
            }
            i += 1;
        }
    }
    let (nr, nc) = (rows.max(0) as usize, cols.max(0) as usize);
    let zero = ctx.core.zero();
    let mut m = Matrix::new(nr, nc, vec![zero; nr * nc]);
    for (k, v) in dok.keys.iter().zip(dok.vals) {
        m.data[k.0 as usize * nc + k.1 as usize] = v;
    }
    Ok(matrix_owner::values::from_arc(Arc::new((
        m,
        MatrixClass::MutableSparse,
    ))))
}

pub static BANDED: Op = Op::function(
    "banded",
    "sympy.matrices.sparsetools.banded",
    &[varargs("args", Ty::Any), varkw("kwargs")],
    Ty::Any,
    banded,
);
