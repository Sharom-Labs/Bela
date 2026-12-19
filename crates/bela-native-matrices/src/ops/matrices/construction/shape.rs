//! The structural methods: transposes, joins, reshaping, diagonals,
//! triangular parts, blocks and the structural predicates.
use bela_matrix::prelude::FunctionsContext as _;
use bela_matrix::prelude::GraphContext as _;
use bela_matrix::prelude::PermanentContext as _;
use bela_matrix::prelude::PredicatesContext as _;
use bela_matrix::prelude::VectorsContext as _;
#[allow(unused_imports)]
use bela_matrix::prelude::*;
#[allow(unused_imports)]
use bela_native_matrix_support::MatrixHost as _;

use bela_core::Error;
use bela_core::matrix_data::Matrix;
use bela_core::matrix_data::MatrixError;
use bela_matrix::Structure;

use super::{fuzzy, ints, matrix_method, recv, same};
use crate::bind::Args;
use crate::context::Ctx;
use crate::error::{NativeError, Result};
use crate::op::{Lit, Ty, opt, pos};
use crate::value::Value;

// MatrixBase.T is an attribute spelling of the existing transpose operation.
static VALUE_ATTRS: crate::object::value::ValueAttrs = crate::object::value::ValueAttrs {
    class: "MatrixBase",
    attrs: &[("T", |c, value| {
        crate::method_dispatch::invoke(c, &TRANSPOSE, value.clone(), vec![])
    })],
};
crate::register_value_attrs! { VALUE_ATTRS, }

const SELF: crate::op::Param = pos("self", Ty::Matrix);

matrix_method!(TRANSPOSE, "transpose", &[SELF], Ty::Matrix, transpose);
matrix_method!(CONJUGATE, "conjugate", &[SELF], Ty::Matrix, conjugate);
matrix_method!(ADJOINT, "adjoint", &[SELF], Ty::Matrix, adjoint);
matrix_method!(TRACE, "trace", &[SELF], Ty::Expr, trace);
matrix_method!(
    ROW_JOIN,
    "row_join",
    &[SELF, pos("other", Ty::Matrix)],
    Ty::Matrix,
    row_join
);
matrix_method!(
    COL_JOIN,
    "col_join",
    &[SELF, pos("other", Ty::Matrix)],
    Ty::Matrix,
    col_join
);
matrix_method!(
    RESHAPE,
    "reshape",
    &[SELF, pos("rows", Ty::Int), pos("cols", Ty::Int)],
    Ty::Matrix,
    reshape
);
matrix_method!(VEC, "vec", &[SELF], Ty::Matrix, vec);
matrix_method!(
    VECH,
    "vech",
    &[
        SELF,
        opt("diagonal", Ty::Truthy, Lit::Bool(true)),
        opt("check_symmetry", Ty::Truthy, Lit::Bool(true)),
    ],
    Ty::Matrix,
    vech
);
matrix_method!(
    DIAGONAL,
    "diagonal",
    &[SELF, opt("k", Ty::Int, Lit::Int(0))],
    Ty::Matrix,
    diagonal
);
matrix_method!(
    ROT90,
    "rot90",
    &[SELF, opt("k", Ty::Int, Lit::Int(1))],
    Ty::Matrix,
    rot90
);
matrix_method!(
    UPPER_TRIANGULAR,
    "upper_triangular",
    &[SELF, opt("k", Ty::Int, Lit::Int(0))],
    Ty::Matrix,
    upper_triangular
);
matrix_method!(
    LOWER_TRIANGULAR,
    "lower_triangular",
    &[SELF, opt("k", Ty::Int, Lit::Int(0))],
    Ty::Matrix,
    lower_triangular
);
matrix_method!(
    GET_DIAG_BLOCKS,
    "get_diag_blocks",
    &[SELF],
    Ty::Any,
    get_diag_blocks
);
matrix_method!(IS_DIAGONAL, "is_diagonal", &[SELF], Ty::Any, is_diagonal);
matrix_method!(
    MINOR_SUBMATRIX,
    "minor_submatrix",
    &[SELF, pos("i", Ty::Int), pos("j", Ty::Int)],
    Ty::Matrix,
    minor_submatrix
);
matrix_method!(
    MINOR_MATRIX,
    "minorMatrix",
    &[SELF, pos("i", Ty::Int), pos("j", Ty::Int)],
    Ty::Matrix,
    minor_submatrix
);
matrix_method!(
    STRONGLY_CONNECTED_COMPONENTS,
    "strongly_connected_components",
    &[SELF],
    Ty::Any,
    strongly_connected_components
);
matrix_method!(
    CONNECTED_COMPONENTS,
    "connected_components",
    &[SELF],
    Ty::Any,
    connected_components
);
matrix_method!(PER, "per", &[SELF], Ty::Expr, per);

/// `NonSquareMatrixError()` (no message), as SymPy raises it bare.
pub fn non_square() -> NativeError {
    crate::error::transport(MatrixError::NonSquare(String::new()))
}

/// SymPy's `str(M.shape)`.
pub fn shape_str(m: &Matrix) -> String {
    format!("({}, {})", m.rows, m.cols)
}

/// SymPy's `as_int(n)` (strict): an integer, else `ValueError`.
pub fn as_int(ctx: &Ctx<'_>, v: &Value) -> Result<i64> {
    if matches!(v, Value::Bool(_)) {
        return Err(not_an_integer(ctx, v)?);
    }
    ctx.index(v, "n").or_else(|e| match e {
        NativeError::Core(Error::Type(_)) => Err(not_an_integer(ctx, v)?),
        e => Err(e),
    })
}

fn not_an_integer(ctx: &Ctx<'_>, v: &Value) -> Result<NativeError> {
    Ok(NativeError::Core(Error::InvalidArgument(format!(
        "{} is not an integer",
        ctx.host.to_str(v)?
    ))))
}

fn transpose(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    Ok(same(recv(ctx, a)?.transpose()))
}

fn conjugate(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let m = recv(ctx, a)?;
    Ok(same(ctx.core.matrix_conjugate_checked(&m)?))
}

fn adjoint(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let m = recv(ctx, a)?;
    Ok(same(ctx.core.matrix_adjoint_checked(&m)?))
}

fn trace(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let m = recv(ctx, a)?;
    if m.rows != m.cols {
        return Err(non_square());
    }
    Ok(Value::Expr(ctx.core.matrix_trace(&m)?))
}

fn row_join(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let m = recv(ctx, a)?;
    let other = ctx.host.matrix(&a.value(1))?;
    Ok(same(m.row_join(&other)?))
}

fn col_join(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let m = recv(ctx, a)?;
    let other = ctx.host.matrix(&a.value(1))?;
    Ok(same(m.col_join(&other)?))
}

fn reshape(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let m = recv(ctx, a)?;
    let (rows, cols) = (a.int(ctx, 1)?, a.int(ctx, 2)?);
    if rows < 0 || cols < 0 || m.rows as i64 * m.cols as i64 != rows * cols {
        return Err(crate::error::transport(MatrixError::Value(format!(
            "Invalid reshape parameters {rows} {cols}"
        ))));
    }
    Ok(same(m.reshape(rows as usize, cols as usize)?))
}

fn vec(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    Ok(same(recv(ctx, a)?.vec()))
}

fn vech(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let m = recv(ctx, a)?;
    if !m.is_square() {
        return Err(non_square());
    }
    if a.truthy(ctx, 2)?
        && ctx
            .core
            .matrix_structure(&m, Structure::Symmetric { simplify: true })
            != Some(true)
    {
        return Err(crate::error::transport(MatrixError::Value(
            "The matrix is not symmetric.".into(),
        )));
    }
    Ok(same(m.vech(a.truthy(ctx, 1)?)))
}

fn diagonal(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let m = recv(ctx, a)?;
    let k = as_int(ctx, &a.value(1))?;
    Ok(same(m.diagonal(k)?))
}

/// `M.rot90(k=1)`: the receiver itself for a multiple of four turns.
fn rot90(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let receiver = a.value(0);
    let k = a.int(ctx, 1)?;
    if k.rem_euclid(4) == 0 {
        return Ok(receiver);
    }
    Ok(same(ctx.host.matrix(&receiver)?.rot90(k)))
}

fn upper_triangular(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let m = recv(ctx, a)?;
    let k = a.int(ctx, 1)?;
    Ok(same(m.triangular_part(ctx.core, k, true)))
}

fn lower_triangular(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let m = recv(ctx, a)?;
    let k = a.int(ctx, 1)?;
    Ok(same(m.triangular_part(ctx.core, k, false)))
}

fn get_diag_blocks(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let m = recv(ctx, a)?;
    let blocks = ctx.core.matrix_diag_blocks(&m);
    // A remainder with rows but no columns: `M[i:, 0]` is SymPy's
    // IndexError.
    let rows: usize = blocks.iter().map(|b| b.rows).sum();
    let cols: usize = blocks.iter().map(|b| b.cols).sum();
    if rows < m.rows && cols == m.cols {
        return Err(crate::error::transport(MatrixError::Index(
            "Index out of range: a[0]".into(),
        )));
    }
    Ok(Value::List(blocks.into_iter().map(same).collect()))
}

fn is_diagonal(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let m = recv(ctx, a)?;
    Ok(fuzzy(ctx.core.matrix_structure(&m, Structure::Diagonal)))
}

/// `M.minor_submatrix(i, j)` (and `minorMatrix`): `M` without row `i`
/// and column `j` (negative indices count from the end).
fn minor_submatrix(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let m = recv(ctx, a)?;
    Ok(same(submatrix(ctx, &m, a.int(ctx, 1)?, a.int(ctx, 2)?)?))
}

pub fn submatrix(_ctx: &Ctx<'_>, m: &Matrix, i: i64, j: i64) -> Result<Matrix> {
    let (rows, cols) = (m.rows as i64, m.cols as i64);
    let i = if i < 0 { i + rows } else { i };
    let j = if j < 0 { j + cols } else { j };
    if !(0..rows).contains(&i) || !(0..cols).contains(&j) {
        return Err(crate::error::transport(MatrixError::Value(format!(
            "`i` and `j` must satisfy 0 <= i < ``M.rows`` ({rows})and 0 <= j < ``M.cols`` ({cols})."
        ))));
    }
    let keep_rows: Vec<usize> = (0..m.rows).filter(|&r| r as i64 != i).collect();
    let keep_cols: Vec<usize> = (0..m.cols).filter(|&c| c as i64 != j).collect();
    Ok(m.extract(&keep_rows, &keep_cols))
}

fn strongly_connected_components(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let m = recv(ctx, a)?;
    if !m.is_square() {
        return Err(non_square());
    }
    let parts = ctx.core.matrix_scc(&m)?;
    Ok(Value::List(
        parts.into_iter().map(|p| Value::List(ints(p))).collect(),
    ))
}

fn connected_components(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let m = recv(ctx, a)?;
    if !m.is_square() {
        return Err(non_square());
    }
    let parts = ctx.core.matrix_connected_components(&m)?;
    Ok(Value::List(
        parts.into_iter().map(|p| Value::List(ints(p))).collect(),
    ))
}

fn per(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let m = recv(ctx, a)?;
    Ok(Value::Expr(ctx.core.matrix_per(&m)?))
}

matrix_method!(
    EXTRACT,
    "extract",
    &[SELF, pos("rowsList", Ty::Any), pos("colsList", Ty::Any)],
    Ty::Matrix,
    extract
);

/// `is_sequence(v)`'s items (a list, a tuple, a `Tuple`, or a host
/// sequence), or None.
fn sequence_items(ctx: &Ctx<'_>, v: &Value) -> Result<Option<Vec<Value>>> {
    Ok(match v {
        Value::List(xs) | Value::Tuple(xs) => Some(xs.clone()),
        Value::Expr(e)
            if matches!(
                e.node(),
                bela_core::Node::Compound(bela_core::Compound::Tuple, _)
            ) =>
        {
            Some(e.args().iter().cloned().map(Value::Expr).collect())
        }
        Value::Foreign(_) => ctx.host.iter_items(v, true)?,
        _ => None,
    })
}

/// `a2idx(j, n)`: `operator.index(j)`, negative indices from the end.
fn a2idx(ctx: &Ctx<'_>, j: &Value, n: usize) -> Result<usize> {
    let index = match j {
        Value::Int(i) => i.to_i64(),
        Value::Bool(b) => Some(i64::from(*b)),
        Value::Expr(e) => match e.as_number() {
            Some(bela_core::Number::Integer(i)) => i.to_i64(),
            _ => None,
        },
        Value::Foreign(_) => ctx.host.int(j).ok().and_then(|i| i.to_i64()),
        _ => None,
    };
    let Some(mut v) = index else {
        return Err(NativeError::Core(Error::Index(format!(
            "Invalid index a[{}]",
            ctx.host.repr(j)?
        ))));
    };
    let n = n as i64;
    if v < 0 {
        v += n;
    }
    if !(0..n).contains(&v) {
        return Err(NativeError::Core(Error::Index(format!(
            "Index out of range: a[{v}]"
        ))));
    }
    Ok(v as usize)
}

/// An index list of `extract`: booleans select, else each is an index.
fn index_list(ctx: &Ctx<'_>, items: &[Value], n: usize) -> Result<Vec<usize>> {
    if !items.is_empty() && items.iter().all(|x| matches!(x, Value::Bool(_))) {
        let mut out = vec![];
        for (k, x) in items.iter().enumerate() {
            if matches!(x, Value::Bool(true)) {
                out.push(a2idx(ctx, &Value::int(k as i64), n)?);
            }
        }
        return Ok(out);
    }
    items.iter().map(|x| a2idx(ctx, x, n)).collect()
}

/// `M.extract(rowsList, colsList)`.
fn extract(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let (rv, cv) = (a.value(1), a.value(2));
    let (Some(rs), Some(cs)) = (sequence_items(ctx, &rv)?, sequence_items(ctx, &cv)?) else {
        return Err(NativeError::Core(Error::Type(
            "rowsList and colsList must be iterable".into(),
        )));
    };
    let m = recv(ctx, a)?;
    let rows = index_list(ctx, &rs, m.rows)?;
    let cols = index_list(ctx, &cs, m.cols)?;
    let data = rows
        .iter()
        .flat_map(|&i| cols.iter().map(move |&j| (i, j)))
        .map(|(i, j)| m.data[i * m.cols + j].clone())
        .collect();
    Ok(same(Matrix::new(rows.len(), cols.len(), data)))
}
