//! The array symbols and elements (`ArraySymbol`, `ArrayElement`,
//! `ZeroArray`, `OneArray`), `Reshape` and `ArrayElementwiseApplyFunc`.
#[allow(unused_imports)]
use crate::prelude::*;

use super::shape::{shape_attr, shape_of, subranks};
use super::{ArrClass as A, is, raw, rel_true, value_error};
use crate::error::{Error, Result};
use crate::expr::{Compound, Context, Expr, Node};
pub use bela_matrices::expressions::applyfunc::class_lambda;
pub use bela_matrices::expressions::applyfunc::elementwise_apply;
pub use bela_matrices::expressions::applyfunc::function_fdiff;
pub use bela_matrices::expressions::applyfunc::is_function_application;

/// `ArraySymbol(symbol, shape)`.
pub fn array_symbol(ctx: &Context, symbol: &Expr, shape: Vec<Expr>) -> Result<Expr> {
    let shape = ctx.tuple(&shape)?;
    Ok(raw(ctx, A::ArraySymbol, vec![symbol.clone(), shape]))
}

/// `ZeroArray(*shape)`: zero without a shape.
pub fn zero_array(ctx: &Context, shape: Vec<Expr>) -> Result<Expr> {
    if shape.is_empty() {
        return Ok(ctx.zero());
    }
    Ok(raw(ctx, A::ZeroArray, shape))
}

/// `OneArray(*shape)`: one without a shape.
pub fn one_array(ctx: &Context, shape: Vec<Expr>) -> Result<Expr> {
    if shape.is_empty() {
        return Ok(ctx.one());
    }
    Ok(raw(ctx, A::OneArray, shape))
}

/// `ArrayElement._check_shape(name, indices)`.
pub fn check_shape(name: &Expr, indices: &[Expr]) -> Result<()> {
    if let Some(shape) = shape_attr(name)? {
        let shape =
            shape.ok_or_else(|| Error::Type("object of type 'NoneType' has no len()".into()))?;
        if indices.len() != shape.len() {
            return Err(Error::Index(
                "number of indices does not match shape of the array".into(),
            ));
        }
        if indices
            .iter()
            .zip(&shape)
            .any(|(i, s)| rel_true(Compound::GreaterThan, i, s))
        {
            return Err(value_error("shape is out of bounds"));
        }
    }
    let zero = name.context().zero();
    if indices
        .iter()
        .any(|i| rel_true(Compound::StrictLessThan, i, &zero))
    {
        return Err(value_error("shape contains negative values"));
    }
    Ok(())
}

/// `ArrayElement(name, indices)`.
pub fn array_element(ctx: &Context, name: &Expr, indices: Vec<Expr>) -> Result<Expr> {
    check_shape(name, &indices)?;
    let t = ctx.tuple(&indices)?;
    Ok(raw(ctx, A::ArrayElement, vec![name.clone(), t]))
}

/// `expr[item]` of an `_ArrayExpr`.
pub fn getitem(e: &Expr, indices: Vec<Expr>) -> Result<Expr> {
    let ctx = e.context();
    check_shape(e, &indices)?;
    match super::class(e) {
        Some(A::ZeroArray) => Ok(ctx.zero()),
        Some(A::OneArray) => Ok(ctx.one()),
        _ => array_element(&ctx, e, indices),
    }
}

/// `ArrayElement._eval_derivative(s)`.
pub fn element_derivative(e: &Expr, s: &Expr) -> Result<Expr> {
    let ctx = e.context();
    if !is(s, A::ArrayElement) {
        return Ok(ctx.zero());
    }
    if s == e {
        return Ok(ctx.one());
    }
    if s.args()[0] != e.args()[0] {
        return Ok(ctx.zero());
    }
    let factors = e.args()[1]
        .args()
        .iter()
        .zip(s.args()[1].args())
        .map(|(i, j)| ctx.kronecker_delta(i, j, None))
        .collect::<Result<Vec<_>>>()?;
    ctx.mul(factors)
}

/// `Reshape(expr, shape)`.
pub fn reshape(ctx: &Context, expr: &Expr, shape: Vec<Expr>) -> Result<Expr> {
    let old = shape_of(expr)?.unwrap_or_default();
    let a = ctx.mul(old)?;
    let b = ctx.mul(shape.clone())?;
    let eq = ctx.relational(Compound::Equality, &a, &b)?;
    if matches!(eq.node(), Node::Special(crate::expr::Special::False)) {
        return Err(value_error("shape mismatch"));
    }
    let t = ctx.tuple(&shape)?;
    Ok(raw(ctx, A::Reshape, vec![expr.clone(), t]))
}

/// `Reshape.doit()` of a node whose expression is done: an explicit
/// array or matrix reshaped.
pub fn reshape_doit(e: &Expr) -> Result<Expr> {
    let ctx = e.context();
    let expr = &e.args()[0];
    let shape = e.args()[1].args().to_vec();
    if let Some(r) = explicit_reshape(expr, &shape)? {
        return Ok(r);
    }
    reshape(&ctx, expr, shape)
}

/// `expr.reshape(*shape)` of an explicit array or matrix; `None` for
/// other expressions.
pub fn explicit_reshape(expr: &Expr, shape: &[Expr]) -> Result<Option<Expr>> {
    let ctx = expr.context();
    if bela_matrices::expressions::is_explicit(expr) {
        if shape.len() != 2 {
            return Err(Error::Type(format!(
                "reshape() takes 3 positional arguments but {} were given",
                shape.len() + 1
            )));
        }
        let m = crate::matrix_node::to_matrix(expr)?;
        let (r, c) = (super::to_usize(&shape[0])?, super::to_usize(&shape[1])?);
        if r * c != m.rows * m.cols {
            return Err(value_error(format!("Invalid reshape parameters {r} {c}")));
        }
        let new = crate::matrix_data::Matrix::new(r, c, m.data.clone());
        return Ok(Some(crate::matrix_node::from_matrix_like(expr, &new)));
    }
    if let Node::Opaque(c, a) = expr.node()
        && super::shape::is_explicit_array_class(c.name())
    {
        let old = super::shape::explicit_array_shape(expr).unwrap_or_default();
        let size = |s: &[Expr]| -> Result<usize> {
            s.iter()
                .try_fold(1usize, |acc, x| Ok(acc * super::to_usize(x)?))
        };
        let (n, m) = (size(&old)?, size(shape)?);
        if n != m {
            return Err(value_error(format!(
                "Expecting reshape size to {n} but got prod({}) = {m}",
                crate::display::to_str(&ctx.tuple(shape)?)
            )));
        }
        let t = ctx.tuple(shape)?;
        return Ok(Some(ctx.opaque(c, &[a[0].clone(), t])?));
    }
    Ok(None)
}

/// `ArrayElementwiseApplyFunc(function, element)`, the function a
/// `Lambda`.
pub fn apply_func(ctx: &Context, function: &Expr, element: &Expr) -> Result<Expr> {
    subranks(element)?;
    Ok(raw(
        ctx,
        A::ArrayElementwiseApplyFunc,
        vec![function.clone(), element.clone()],
    ))
}

/// Explicit rank-zero elementwise application is a scalar call, not an
/// array `applyfunc`. The boundary may need to unwrap a rank-zero NDimArray.
pub fn explicit_scalar_function(e: &Expr) -> Result<Option<Expr>> {
    if is(e, A::ArrayElementwiseApplyFunc) && super::shape::get_rank(&e.args()[1])? == 0 {
        return Ok(Some(e.args()[0].clone()));
    }
    Ok(None)
}
