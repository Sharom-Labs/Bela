//! Functions of a matrix (`exp`, `log`, `analytic_func`), the LU
//! decompositions with their zero test, and inserting rows or columns.
use bela_matrix::prelude::DetContext as _;
use bela_matrix::prelude::FunctionsContext as _;
#[allow(unused_imports)]
use bela_matrix::prelude::*;
#[allow(unused_imports)]
use bela_native_matrix_support::MatrixHost as _;

use bela_core::matrix_data::Matrix;
use bela_core::matrix_data::MatrixError;
use bela_core::matrix_data::ZeroTest;
use bela_core::{Error, Expr, Node};

use super::shape::{as_int, non_square};
use super::{matrix_method, of, recv, same};
use crate::bind::Args;
use crate::context::Ctx;
use crate::error::{NativeError, Result};
use crate::op::{Lit, Op, Ty, opt, pos};
use crate::{MatrixClass, Value};

const SELF: crate::op::Param = pos("self", Ty::Matrix);
const ISZERO: crate::op::Param = opt("iszerofunc", Ty::Callable, Lit::Name("_iszero"));
const LU_PARAMS: &[crate::op::Param] = &[
    SELF,
    ISZERO,
    opt("simpfunc", Ty::Callable, Lit::None),
    opt("rankcheck", Ty::Truthy, Lit::Bool(false)),
];

matrix_method!(EXP, "exp", &[SELF], Ty::Matrix, exp);
matrix_method!(
    LOG,
    "log",
    &[SELF, opt("simplify", Ty::Callable, Lit::Name("cancel"))],
    Ty::Matrix,
    log
);
matrix_method!(
    ANALYTIC_FUNC,
    "analytic_func",
    &[SELF, pos("f", Ty::Basic), pos("x", Ty::Basic)],
    Ty::Matrix,
    analytic_func
);
pub static IMMUTABLE_ANALYTIC_FUNC: Op = Op::alias(
    &ANALYTIC_FUNC,
    "ImmutableRepMatrix.analytic_func",
    "sympy.matrices.immutable.ImmutableRepMatrix.analytic_func",
    "ImmutableRepMatrix",
);
matrix_method!(
    LU_DECOMPOSITION_SIMPLE,
    "LUdecomposition_Simple",
    LU_PARAMS,
    Ty::Any,
    lu_decomposition_simple
);
matrix_method!(
    LU_DECOMPOSITION,
    "LUdecomposition",
    LU_PARAMS,
    Ty::Any,
    lu_decomposition
);
matrix_method!(
    ROW_INSERT,
    "row_insert",
    &[SELF, pos("pos", Ty::Int), pos("other", Ty::Matrix)],
    Ty::Matrix,
    row_insert
);
matrix_method!(
    COL_INSERT,
    "col_insert",
    &[SELF, pos("pos", Ty::Int), pos("other", Ty::Matrix)],
    Ty::Matrix,
    col_insert
);

fn exp(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let m = recv(ctx, a)?;
    let core = ctx.core;
    Ok(same(ctx.detached(|| core.matrix_exp(&m))?))
}

/// `M.log(simplify=cancel)`: only SymPy's own simplifications.
fn log(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let m = recv(ctx, a)?;
    let simplify = a.value(1);
    let known = matches!(simplify, Value::None | Value::Bool(false))
        || ctx.host.is_builtin(&simplify, "cancel");
    if !known {
        return Err(crate::error::transport(MatrixError::NotImplemented(
            "log with a custom simplify".into(),
        )));
    }
    let core = ctx.core;
    let cancel = !matches!(simplify, Value::None | Value::Bool(false));
    Ok(same(ctx.detached(|| core.matrix_log(&m, cancel))?))
}

fn free_in(ctx: &Ctx<'_>, xs: &[Expr], x: &Expr) -> bool {
    xs.iter().any(|e| ctx.core.free_symbols(e).contains(x))
}

/// `M.analytic_func(f, x)`.
fn analytic_func(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let m = recv(ctx, a)?;
    let (f, x) = (a.expr(ctx, 1)?, a.expr(ctx, 2)?);
    if !m.is_square() {
        return Err(non_square());
    }
    let show = |e: &Expr| bela_core::display::to_str_checked(e);
    let invalid = |msg: String| NativeError::Core(Error::InvalidArgument(msg));
    if !matches!(x.node(), Node::Symbol(_)) {
        return Err(invalid(format!("{} must be a symbol.", show(&x)?)));
    }
    if !free_in(ctx, std::slice::from_ref(&f), &x) {
        return Err(invalid(format!(
            "{} must be a parameter of {}.",
            show(&x)?,
            show(&f)?
        )));
    }
    if free_in(ctx, &m.data, &x) {
        let shown = same(m.clone()).py_str()?;
        return Err(invalid(format!(
            "{} must not be a parameter of {shown}.",
            show(&x)?
        )));
    }
    let core = ctx.core;
    Ok(same(
        ctx.detached(|| core.matrix_analytic_func(&m, &f, &x))?,
    ))
}

/// The LU zero test: `iszerofunc(e)` read by truth, or (pivot search) as
/// `== False` / `is None` / else nonzero, as SymPy reads it. An answer `None`
/// is not taken for "nonzero" by either.
pub fn lu_zero(ctx: &Ctx<'_>, zero: &Value, e: &Expr, truth: bool) -> Result<Option<bool>> {
    if matches!(zero, Value::Builtin("_iszero")) {
        return Ok(ctx.core.zero_test(ZeroTest::IsZero, e));
    }
    let v = ctx.host.call(zero, vec![Value::Expr(e.clone())])?;
    if truth && !v.is_none() {
        return Ok(Some(ctx.truthy(&v)?));
    }
    if ctx.host.eq_bool(&v, false)? {
        Ok(Some(false))
    } else if v.is_none() {
        Ok(None)
    } else {
        Ok(Some(true))
    }
}

/// `LUdecomposition_Simple`'s combined matrix and row swaps.
fn lu_simple(ctx: &Ctx<'_>, a: &Args) -> Result<(Matrix, Vec<(usize, usize)>)> {
    let m = recv(ctx, a)?;
    if !a.value(2).is_none() {
        return Err(NativeError::Core(Error::NotImplemented(
            "LU decomposition with simpfunc".into(),
        )));
    }
    let rankcheck = a.truthy(ctx, 3)?;
    let zero = a.value(1);
    ctx.core
        .lu_decomposition_with_zero(&m, rankcheck, &mut |e, truth| lu_zero(ctx, &zero, e, truth))
}

fn swaps(s: Vec<(usize, usize)>) -> Value {
    Value::List(
        s.into_iter()
            .map(|(i, j)| Value::List(vec![Value::int(i as i64), Value::int(j as i64)]))
            .collect(),
    )
}

/// `M.LUdecomposition_Simple(iszerofunc=_iszero, simpfunc=None,
/// rankcheck=False)`: a `MutableDenseMatrix` (the receiver's class when
/// empty, as SymPy's `M.zeros`) and the swaps.
fn lu_decomposition_simple(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let (t, s) = lu_simple(ctx, a)?;
    let class = if t.rows == 0 || t.cols == 0 {
        MatrixClass::Receiver
    } else {
        MatrixClass::MutableDense
    };
    Ok(Value::Tuple(vec![of(t, class), swaps(s)]))
}

/// `M.LUdecomposition(...)`: `L`, `U` (the receiver's class) and the
/// swaps.
fn lu_decomposition(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let (packed, swaps_found) = lu_simple(ctx, a)?;
    let (lower, upper) = bela_matrix::split_lu(ctx.core, &packed);
    Ok(Value::Tuple(vec![
        same(lower),
        same(upper),
        swaps(swaps_found),
    ]))
}

/// `M.row_insert(pos, other)` / `col_insert`: an empty receiver gives
/// `other` in its class.
fn insert(ctx: &Ctx<'_>, a: &Args, rows: bool) -> Result<Value> {
    let m = recv(ctx, a)?;
    let other = ctx.host.matrix(&a.value(2))?;
    if m.data.is_empty() && m.rows == 0 && m.cols == 0 {
        return Ok(same(other));
    }
    let pos = as_int(ctx, &a.value(1))?;
    let r = if rows {
        m.row_insert(pos, &other)?
    } else {
        m.col_insert(pos, &other)?
    };
    Ok(same(r))
}

fn row_insert(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    insert(ctx, a, true)
}

fn col_insert(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    insert(ctx, a, false)
}
