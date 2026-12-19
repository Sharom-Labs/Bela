//! `M.elementary_row_op(...)` and `M.elementary_col_op(...)`: SymPy's
//! `_normalize_op_args` (the line numbers under several keyword names)
//! and the operation (`bela_matrix`).

use bela_core::matrix_data::ElementaryOp;
use bela_core::{Error, Expr};

use super::{matrix_method, recv, same};
use crate::bind::Args;
use crate::context::Ctx;
use crate::error::{NativeError, Result};
use crate::op::{Lit, Op, Ty, opt, pos};
use crate::value::Value;

const SELF: crate::op::Param = pos("self", Ty::Matrix);
const OP: crate::op::Param = opt("op", Ty::Str, Lit::Str("n->kn"));
const K: crate::op::Param = opt("k", Ty::Any, Lit::None);

matrix_method!(
    ELEMENTARY_ROW_OP,
    "elementary_row_op",
    &[
        SELF,
        OP,
        opt("row", Ty::Any, Lit::None),
        K,
        opt("row1", Ty::Any, Lit::None),
        opt("row2", Ty::Any, Lit::None),
    ],
    Ty::Matrix,
    elementary_row_op
);
matrix_method!(
    ELEMENTARY_COL_OP,
    "elementary_col_op",
    &[
        SELF,
        OP,
        opt("col", Ty::Any, Lit::None),
        K,
        opt("col1", Ty::Any, Lit::None),
        opt("col2", Ty::Any, Lit::None),
    ],
    Ty::Matrix,
    elementary_col_op
);
pub static REDUCTIONS_ELEMENTARY_ROW_OP: Op = Op::alias(
    &ELEMENTARY_ROW_OP,
    "MatrixReductions.elementary_row_op",
    "sympy.matrices.matrices.MatrixReductions.elementary_row_op",
    "MatrixReductions",
);
pub static REDUCTIONS_ELEMENTARY_COL_OP: Op = Op::alias(
    &ELEMENTARY_COL_OP,
    "MatrixReductions.elementary_col_op",
    "sympy.matrices.matrices.MatrixReductions.elementary_col_op",
    "MatrixReductions",
);

fn bad(msg: String) -> NativeError {
    NativeError::Core(Error::InvalidArgument(msg))
}

fn elementary_row_op(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    elementary(ctx, a, "row")
}

fn elementary_col_op(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    elementary(ctx, a, "col")
}

fn elementary(ctx: &Ctx<'_>, a: &Args, kind: &str) -> Result<Value> {
    let op = ctx.string(&a.value(1), "op")?;
    if !matches!(op.as_str(), "n->kn" | "n<->m" | "n->n+km") {
        return Err(bad(format!(
            "Unknown {kind} operation '{op}'. Valid col operations are 'n->kn', 'n<->m', 'n->n+km'"
        )));
    }
    let m = recv(ctx, a)?;
    let rows = kind == "row";
    let lines = if rows { m.rows } else { m.cols };
    // A Python `bool` is the integer it equals (a line number or factor).
    let given = |i: usize| match a.value(i) {
        Value::None => None,
        Value::Bool(b) => Some(Value::int(i64::from(b))),
        v => Some(v),
    };
    let (line, k, line1, line2) = (given(2), given(3), given(4), given(5));
    let op = normalize(ctx, &op, line, k, line1, line2, kind, lines)?;
    Ok(same(ctx.core.matrix_elementary_op(&m, &op, rows)))
}

/// A Python `bool` factor counts as its integer (a sympified `true` would
/// not).
fn factor(ctx: &Ctx<'_>, k: &Value) -> Result<Expr> {
    match k {
        Value::Bool(b) => Ok(ctx.core.integer(bela_core::Integer::from(i64::from(*b)))),
        other => ctx.convert(other),
    }
}

/// A line number in range (`0 <= x < lines`, compared as Python does).
fn line_index(ctx: &Ctx<'_>, x: &Value, kind: &str, lines: usize) -> Result<usize> {
    let e = ctx.convert(x)?;
    let n = ctx.core.integer(bela_core::Integer::from(lines as i64));
    let in_range = !ctx.host.lt(&e, &ctx.core.zero())? && ctx.host.lt(&e, &n)?;
    if !in_range {
        return Err(bad(format!(
            "This matrix does not have a {kind} '{}'",
            ctx.host.to_str(x)?
        )));
    }
    Ok(ctx.index(x, kind)? as usize)
}

/// Python's `set` of line values: distinct, small integers in ascending
/// (hash) order.
fn distinct(ctx: &Ctx<'_>, xs: &[&Value]) -> Result<Vec<Value>> {
    let mut out: Vec<(Expr, Value)> = vec![];
    for x in xs {
        let e = ctx.convert(x)?;
        if !out.iter().any(|(f, _)| *f == e) {
            out.push((e, (*x).clone()));
        }
    }
    let small: Option<Vec<i64>> = out
        .iter()
        .map(|(e, _)| match e.as_number() {
            Some(bela_core::Number::Integer(i)) => i.to_i64().filter(|i| (0..8).contains(i)),
            _ => None,
        })
        .collect();
    if let Some(keys) = small {
        let mut pairs: Vec<(i64, Value)> =
            keys.into_iter().zip(out.into_iter().map(|p| p.1)).collect();
        pairs.sort_by_key(|p| p.0);
        return Ok(pairs.into_iter().map(|p| p.1).collect());
    }
    Ok(out.into_iter().map(|p| p.1).collect())
}

#[allow(clippy::too_many_arguments)]
fn normalize(
    ctx: &Ctx<'_>,
    op: &str,
    line: Option<Value>,
    k: Option<Value>,
    line1: Option<Value>,
    line2: Option<Value>,
    kind: &str,
    lines: usize,
) -> Result<ElementaryOp> {
    match op {
        "n->kn" => {
            let (Some(c), Some(k)) = (line.as_ref().or(line1.as_ref()), k.as_ref()) else {
                return Err(bad(format!(
                    "For a {kind} operation 'n->kn' you must provide the kwargs `{kind}` and `k`"
                )));
            };
            let i = line_index(ctx, c, kind, lines)?;
            Ok(ElementaryOp::Scale(i, factor(ctx, k)?))
        }
        "n<->m" => {
            let all: Vec<&Value> = [&line, &k, &line1, &line2].into_iter().flatten().collect();
            let mut cols = distinct(ctx, &all)?;
            if cols.len() > 2 {
                let some: Vec<&Value> = [&line, &line1, &line2].into_iter().flatten().collect();
                cols = distinct(ctx, &some)?;
            }
            if cols.len() != 2 {
                return Err(bad(format!(
                    "For a {kind} operation 'n<->m' you must provide the kwargs `{kind}1` and `{kind}2`"
                )));
            }
            let i = line_index(ctx, &cols[0], kind, lines)?;
            let j = line_index(ctx, &cols[1], kind, lines)?;
            Ok(ElementaryOp::Swap(i, j))
        }
        _ => {
            let c = line.as_ref().or(line1.as_ref());
            let c2 = line2.as_ref().or(line1.as_ref());
            let (Some(c), Some(k), Some(c2)) = (c, k.as_ref(), c2) else {
                return Err(bad(format!(
                    "For a {kind} operation 'n->n+km' you must provide the kwargs `{kind}`, `k`, and `{kind}2`"
                )));
            };
            if ctx.convert(c)? == ctx.convert(c2)? {
                return Err(bad(format!(
                    "For a {kind} operation 'n->n+km' `{kind}` and `{kind}2` must be different."
                )));
            }
            let i = line_index(ctx, c, kind, lines)?;
            let j = line_index(ctx, c2, kind, lines)?;
            Ok(ElementaryOp::AddMultiple(i, factor(ctx, k)?, j))
        }
    }
}
