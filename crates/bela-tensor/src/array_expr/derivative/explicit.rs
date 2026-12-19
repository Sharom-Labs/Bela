//! Explicit input classification, variable materialization and gradient
//! arithmetic. The host only supplies scalar protocols and literal boxing.
#[allow(unused_imports)]
use crate::prelude::*;

use super::{DerivativeEngine, shape_vec, zero_of};
use crate::array::{self as ar, Array, Storage};
use crate::array_expr::{ArrClass, elements, is, shape};
use crate::error::{Error, Result};
use crate::expr::{Expr, Node};
use std::collections::BTreeMap;
use bela_matrices::expressions as mx;

fn concrete_shape(e: &Expr) -> Result<Option<Vec<usize>>> {
    Ok(shape_vec(e)?
        .iter()
        .map(|d| mx::as_int(d).and_then(|i| usize::try_from(i).ok()))
        .collect())
}

/// Read native immutable matrix/array storage without calling Python math.
fn read(e: &Expr) -> Result<Option<Array>> {
    if mx::is_explicit(e) {
        let m = crate::matrix_node::to_matrix(e)?;
        return Ok(Some(Array {
            shape: vec![m.rows, m.cols],
            storage: Storage::Dense(m.data),
        }));
    }
    if !shape::is_explicit_array(e) {
        return Ok(None);
    }
    let dims = concrete_shape(e)?.ok_or_else(|| Error::Type("non-integer array shape".into()))?;
    let a = e.args();
    let sparse = matches!(e.node(), Node::Opaque(c, _) if c.name()=="ImmutableSparseNDimArray");
    let storage = if sparse {
        let mut values = BTreeMap::new();
        for pair in a[0].args() {
            let p = pair.args();
            let i = mx::as_int(&p[0])
                .and_then(|i| usize::try_from(i).ok())
                .ok_or_else(|| Error::Type("non-integer sparse array index".into()))?;
            values.insert(i, p[1].clone());
        }
        Storage::Sparse(values)
    } else {
        Storage::Dense(a[0].args().to_vec())
    };
    Ok(Some(Array {
        shape: dims,
        storage,
    }))
}

fn variables(x: &Expr) -> Result<(Array, bool)> {
    if let Some(array) = read(x)? {
        return Ok((array, true));
    }
    if (mx::is_matrix(x) || is(x, ArrClass::ArraySymbol))
        && let Some(dims) = concrete_shape(x)?
    {
        let ctx = x.context();
        let count = ar::size(&dims).map_err(Error::InvalidArgument)?;
        let data = (0..count)
            .map(|i| {
                let indices = ar::coordinates(i, &dims)
                    .iter()
                    .map(|&i| ctx.int(i as i64))
                    .collect::<Vec<_>>();
                if mx::is_matrix(x) {
                    mx::matexpr::getitem(x, &indices[0], &indices[1])
                } else {
                    elements::getitem(x, indices)
                }
            })
            .collect::<Result<Vec<_>>>()?;
        return Ok((
            Array {
                shape: dims,
                storage: Storage::Dense(data),
            },
            true,
        ));
    }
    Ok((
        Array {
            shape: vec![],
            storage: Storage::Dense(vec![x.clone()]),
        },
        false,
    ))
}

/// Public matrix differentiation already admits matrix-valued fields in
/// 1.14 containers. Preserve those fields (and their symbolic dimensions)
/// instead of replacing a matrix derivative by scalar zero or a held call.
/// Ordinary NDimArray gradients retain their scalar-tensor convention.
pub(super) fn mixed_matrix(
    engine: &DerivativeEngine<'_>,
    e: &Expr,
    x: &Expr,
) -> Result<Option<Expr>> {
    let ctx = e.context();
    ctx.check(x)?;
    let (expression, variables, explicit_matrix) = if let Some(expression) = read(e)? {
        if !mx::is_matrix(x) || mx::is_explicit(x) {
            return Ok(None);
        }
        if !mx::is_explicit(e) {
            if !engine.backend.valid_variable(x)? {
                return Err(Error::InvalidArgument("cannot derive by this array".into()));
            }
            if concrete_shape(x)?.is_none()
                && !ctx.free_symbols(e).is_disjoint(&ctx.free_symbols(x))
            {
                return Ok(None);
            }
            return derive(engine, e, x);
        }
        (
            expression,
            Array {
                shape: vec![],
                storage: Storage::Dense(vec![x.clone()]),
            },
            true,
        )
    } else if mx::is_matrix(e) && !mx::is_explicit(e) {
        let Some(variables) = read(x)? else {
            return Ok(None);
        };
        (
            Array {
                shape: vec![],
                storage: Storage::Dense(vec![e.clone()]),
            },
            variables,
            false,
        )
    } else {
        return Ok(None);
    };
    let gradient = ar::derivative::derive_by_array(
        &ctx,
        &expression,
        &variables,
        true,
        |variable| engine.backend.valid_variable(variable),
        |expression, variable| engine.backend.scalar_diff(expression, variable),
    )?;
    if explicit_matrix {
        let Storage::Dense(values) = gradient.storage else {
            return Err(Error::Type("matrix gradient storage was not dense".into()));
        };
        return crate::matrix_node::new(&ctx, gradient.shape[0], gradient.shape[1], values)
            .map(Some);
    }
    Ok(Some(engine.backend.array_literal(gradient)?))
}

/// The array-expression API, unlike public matrix block differentiation,
/// prepends scalar variable axes to scalar expression axes.
pub(super) fn symbolic_matrix_by_explicit(
    engine: &DerivativeEngine<'_>,
    e: &Expr,
    x: &Expr,
) -> Result<Option<Expr>> {
    let ctx = e.context();
    ctx.check(x)?;
    if !mx::is_matrix(e) || mx::is_explicit(e) || read(x)?.is_none() {
        return Ok(None);
    }
    let (variable_array, is_array) = variables(x)?;
    if ctx.free_symbols(e).is_disjoint(&ctx.free_symbols(x)) {
        // Independence proves the value without materializing a symbolic
        // expression shape, but does not certify the variable protocol.
        let invalid = || Error::InvalidArgument("cannot derive by this array".into());
        if matches!(&variable_array.storage, Storage::Sparse(values) if ar::size(&variable_array.shape).map_err(Error::InvalidArgument)? > values.len())
        {
            return Err(invalid());
        }
        let entries: Box<dyn Iterator<Item = &Expr>> = match &variable_array.storage {
            Storage::Dense(values) => Box::new(values.iter()),
            Storage::Sparse(values) => Box::new(values.values()),
        };
        for variable in entries {
            if is_array && !engine.backend.valid_variable(variable)? {
                return Err(invalid());
            }
        }
        return Ok(Some(zero_of(&ctx, x, e)?));
    }
    let (expression, concrete) = variables(e)?;
    if !concrete {
        return Err(Error::NotImplemented(
            "could not determine derivative".into(),
        ));
    }
    let array = ar::derivative::derive_by_array(
        &ctx,
        &expression,
        &variable_array,
        is_array,
        |variable| engine.backend.valid_variable(variable),
        |expression, variable| engine.backend.scalar_diff(expression, variable),
    )?;
    Ok(Some(engine.backend.array_literal(array)?))
}

pub(super) fn derive(engine: &DerivativeEngine<'_>, e: &Expr, x: &Expr) -> Result<Option<Expr>> {
    let Some(expression) = read(e)? else {
        return Ok(None);
    };
    let ctx = e.context();
    if ctx.free_symbols(e).is_disjoint(&ctx.free_symbols(x)) {
        return Ok(Some(zero_of(&ctx, x, e)?));
    }
    if mx::is_explicit(e)
        && (!mx::is_matrix(x) || (!mx::is_explicit(x) && concrete_shape(x)?.is_none()))
    {
        return Err(Error::NotImplemented(
            "could not determine derivative".into(),
        ));
    }
    let (variables, is_array) = variables(x)?;
    let array = ar::derivative::derive_by_array(
        &ctx,
        &expression,
        &variables,
        is_array,
        |variable| engine.backend.valid_variable(variable),
        |expression, variable| engine.backend.scalar_diff(expression, variable),
    )?;
    Ok(Some(engine.backend.array_literal(array)?))
}
