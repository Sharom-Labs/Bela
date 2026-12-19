//! Vector operations and quantities: `dot`, `cross`, `hat`, `vee`,
//! `norm`, the singular values and the dual tensor.
use bela_matrix::prelude::AnalyticContext as _;
use bela_matrix::prelude::PredicatesContext as _;
use bela_matrix::prelude::VectorsContext as _;
#[allow(unused_imports)]
use bela_matrix::prelude::*;
#[allow(unused_imports)]
use bela_native_matrix_support::MatrixHost as _;
#[allow(unused_imports)]
use bela_native_polys::{CtxPolysExt as _, HostPolysExt as _, ValueExt as _};

use bela_core::Error;
use bela_core::matrix_data::Matrix;
use bela_core::matrix_data::MatrixError;
use bela_matrix::Conjugate;
use bela_matrix::Structure;

use super::shape::shape_str;
use super::{matrix_method, of, recv, same};
use crate::bind::Args;
use crate::context::Ctx;
use crate::error::{NativeError, Result};
use crate::op::{Lit, Ty, opt, pos};
use crate::{MatrixClass, Value};

const SELF: crate::op::Param = pos("self", Ty::Matrix);

matrix_method!(
    DOT,
    "dot",
    &[
        SELF,
        pos("b", Ty::Any),
        opt("hermitian", Ty::Any, Lit::None),
        opt("conjugate_convention", Ty::Any, Lit::None),
    ],
    Ty::Expr,
    dot
);
matrix_method!(
    CROSS,
    "cross",
    &[SELF, pos("b", Ty::Any)],
    Ty::Matrix,
    cross
);
matrix_method!(HAT, "hat", &[SELF], Ty::Matrix, hat);
matrix_method!(VEE, "vee", &[SELF], Ty::Matrix, vee);
matrix_method!(
    NORM,
    "norm",
    &[SELF, opt("ord", Ty::Any, Lit::None)],
    Ty::Expr,
    norm
);
matrix_method!(
    SINGULAR_VALUES,
    "singular_values",
    &[SELF],
    Ty::Any,
    singular_values
);
matrix_method!(
    CONDITION_NUMBER,
    "condition_number",
    &[SELF],
    Ty::Expr,
    condition_number
);
matrix_method!(DUAL, "dual", &[SELF], Ty::Matrix, dual);

fn shape_error(msg: String) -> NativeError {
    crate::error::transport(MatrixError::Shape(msg))
}

/// The items of a sequence argument (`is_sequence(b)`), or None.
fn sequence(ctx: &Ctx<'_>, v: &Value) -> Result<Option<Vec<Value>>> {
    match v {
        Value::List(xs) | Value::Tuple(xs) => Ok(Some(xs.clone())),
        Value::Expr(_) => Ok(None),
        Value::Payload(__n16_payload_0)
            if bela_native_polys::models::transport::POLY
                .borrow(&__n16_payload_0)
                .is_some_and(|__n16_data| matches!(__n16_data, _)) =>
        {
            let _ = bela_native_polys::models::transport::POLY
                .borrow(&__n16_payload_0)
                .expect("checked descriptor");
            Ok(None)
        }
        Value::Str(_) => Ok(None),
        _ => ctx.host.iter_items(v, true),
    }
}

/// `Matrix(seq)`: a column of scalars, or the rows of a nested sequence.
fn matrix_of_sequence(ctx: &Ctx<'_>, items: &[Value]) -> Result<Matrix> {
    let mut rows = vec![];
    for item in items {
        match sequence(ctx, item)? {
            Some(row) => rows.push(
                row.iter()
                    .map(|x| ctx.sympify_expr(x))
                    .collect::<Result<Vec<_>>>()?,
            ),
            None => rows.push(vec![ctx.sympify_expr(item)?]),
        }
    }
    let cols = rows.first().map_or(0, Vec::len);
    if rows.iter().any(|r| r.len() != cols) {
        return Err(crate::error::transport(MatrixError::Value(
            "mismatched dimensions".into(),
        )));
    }
    Ok(Matrix::new(rows.len(), cols, rows.concat()))
}

/// `M.dot(b, hermitian=None, conjugate_convention=None)`.
fn dot(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let m = recv(ctx, a)?;
    let b = a.value(1);
    let b = if ctx.host.is_explicit_matrix(&b) {
        ctx.host.matrix(&b)?
    } else {
        let Some(items) = sequence(ctx, &b)? else {
            return Err(NativeError::Core(Error::Type(format!(
                "`b` must be an ordered iterable or Matrix, not {}.",
                ctx.host.type_repr(&b)
            ))));
        };
        if items.len() != m.cols && items.len() != m.rows {
            return Err(shape_error(format!(
                "Dimensions incorrect for dot product: {}, {}",
                shape_str(&m),
                items.len()
            )));
        }
        matrix_of_sequence(ctx, &items)?
    };
    let mut hermitian = a.value(2);
    let mut convention = a.value(3);
    if !convention.is_none() && hermitian.is_none() {
        hermitian = Value::Bool(true);
    }
    if ctx.truthy(&hermitian)? && convention.is_none() {
        convention = Value::str("maths");
    }
    let mut conj = Conjugate::None;
    if ctx.host.eq_bool(&hermitian, true)? {
        let name = match &convention {
            Value::Str(s) => Some(s.to_string()),
            other => ctx.host.str_arg(other),
        };
        conj = match name.as_deref() {
            Some("maths" | "left" | "math") => Conjugate::Left,
            Some("physics" | "right") => Conjugate::Right,
            _ => {
                return Err(NativeError::Core(Error::InvalidArgument(
                    "Unknown conjugate_convention was entered. conjugate_convention must be \
                     one of the following: math, maths, left, physics or right."
                        .into(),
                )));
            }
        };
    }
    Ok(Value::Expr(ctx.core.matrix_dot(&m, &b, conj)?))
}

/// `M.cross(b)`.
fn cross(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let m = recv(ctx, a)?;
    let b = a.value(1);
    if !ctx.host.is_explicit_matrix(&b) {
        return Err(NativeError::Core(Error::Type(format!(
            "{} must be a Matrix, not {}.",
            ctx.host.to_str(&b)?,
            ctx.host.type_repr(&b)
        ))));
    }
    let b = ctx.host.matrix(&b)?;
    Ok(same(ctx.core.matrix_cross(&m, &b)?))
}

fn hat(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let m = recv(ctx, a)?;
    Ok(same(ctx.core.matrix_hat(&m)?))
}

/// `M.vee()`: the vector of a skew-symmetric 3x3 matrix.
fn vee(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let m = recv(ctx, a)?;
    if (m.rows, m.cols) != (3, 3) {
        return Err(shape_error(format!(
            "Dimensions incorrect, expected (3, 3), got {}",
            shape_str(&m)
        )));
    }
    let anti = Structure::AntiSymmetric { simplify: true };
    if ctx.core.matrix_structure(&m, anti) != Some(true) {
        return Err(crate::error::transport(MatrixError::Value(
            "Matrix is not skew-symmetric".into(),
        )));
    }
    let v = vec![
        m.get(2, 1).clone(),
        m.get(0, 2).clone(),
        m.get(1, 0).clone(),
    ];
    Ok(same(Matrix::new(3, 1, v)))
}

/// `M.norm(ord=None)`: a string order names the Frobenius norm of a
/// matrix.
fn norm(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let m = recv(ctx, a)?;
    let vector = m.rows == 1 || m.cols == 1;
    let ord = a.value(1);
    let name = match &ord {
        Value::Str(s) => Some(s.to_string()),
        Value::None | Value::Int(_) | Value::Float(_) | Value::Expr(_) => None,
        other => ctx.host.str_arg(other),
    };
    let ord = match name {
        Some(name) => {
            if vector {
                return Err(NativeError::Core(Error::InvalidArgument(
                    "Expected order to be Number, Symbol, oo".into(),
                )));
            }
            if !["f", "fro", "frobenius", "vector"].contains(&name.to_lowercase().as_str()) {
                return Err(crate::error::transport(MatrixError::NotImplemented(
                    "Matrix Norms under development".into(),
                )));
            }
            None
        }
        None if ord.is_none() => None,
        None => Some(ctx.sympify_expr(&ord)?),
    };
    Ok(Value::Expr(ctx.core.matrix_norm(&m, ord.as_ref())?))
}

fn singular_values(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let m = recv(ctx, a)?;
    let vals = ctx.core.matrix_singular_values(&m)?;
    Ok(Value::List(vals.into_iter().map(Value::Expr).collect()))
}

fn condition_number(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let m = recv(ctx, a)?;
    Ok(Value::Expr(ctx.core.matrix_condition_number(&m)?))
}

/// `M.dual()`: a `MutableDenseMatrix`.
fn dual(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let m = recv(ctx, a)?;
    Ok(of(ctx.core.matrix_dual(&m)?, MatrixClass::MutableDense))
}
