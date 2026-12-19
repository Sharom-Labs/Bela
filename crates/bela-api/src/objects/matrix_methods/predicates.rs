//! Typed structural predicate results, without projecting unknown to a symbol.
use crate::objects::geometry_methods::{D, bind_method, p};
use crate::objects::{MatrixValue, Value};
#[allow(unused_imports)]
use crate::prelude::*;
use crate::{Context, Error, Result};
use num_traits::Zero;
use std::sync::Arc;
use bela_matrix::Structure;
use bela_matrix::prelude::PredicatesContext as _;
use bela_matrix::prelude::RootContext as _;
#[allow(unused_imports)]
use bela_matrix::prelude::*;

fn truth(value: &Value) -> Result<bool> {
    crate::objects::truth::truth(value)
}

pub(super) fn supports(name: &str) -> bool {
    Structure::from_name(name, true).is_some() || matches!(name, "is_Identity" | "is_nilpotent")
}

pub(super) fn method(
    c: &Context,
    value: &Arc<MatrixValue>,
    name: &str,
    args: &[Value],
    kw: &[(String, Value)],
) -> Result<Option<Value>> {
    if name == "is_nilpotent" {
        bind_method(c, "MatrixBase.is_nilpotent", &[], args, kw)?;
        let answer = c.matrix_is_nilpotent(&value.snapshot()?)?;
        if let Some(error) = crate::take_pending_error() {
            return Err(error);
        }
        return Ok(Some(Value::Bool(answer)));
    }
    if Structure::from_name(name, true).is_none() && name != "is_Identity" {
        return Ok(None);
    }
    let method = matches!(name, "is_symmetric" | "is_anti_symmetric" | "is_diagonal");
    let simplify = if matches!(name, "is_symmetric" | "is_anti_symmetric") {
        let display = if name == "is_symmetric" {
            "MatrixBase.is_symmetric"
        } else {
            "MatrixBase.is_anti_symmetric"
        };
        let bound = bind_method(c, display, &[p("simplify", D::Bool(true))], args, kw)?;
        if matches!(bound[0], Value::Callable(_)) {
            let matrix = value.snapshot()?;
            let apply = |entry: &crate::Expr| {
                crate::objects::invoke(c, &bound[0], &[Value::expression(entry.clone())], &[])
            };
            let answer = if name == "is_symmetric" {
                let image_zero = |entry: &crate::Expr| {
                    let image = apply(entry)?;
                    if value.sparse && !truth(&image)? {
                        return Ok(true);
                    }
                    Ok(match image {
                        Value::Int(n) => n == 0,
                        Value::BigInt(n) => n.is_zero(),
                        Value::Expr(e) => e == c.zero(),
                        Value::Bool(_) | Value::None | Value::Float(_) => false,
                        _ => {
                            return Err(Error::Unsupported(
                                "matrix symmetry callback image class".into(),
                            ));
                        }
                    })
                };
                Some(if value.sparse {
                    c.matrix_symmetric_sparse_with(&matrix, image_zero)?
                } else {
                    c.matrix_symmetric_with(&matrix, image_zero)?
                })
            } else {
                c.matrix_anti_symmetric_with(
                    &matrix,
                    |i, j| {
                        let entry = crate::objects::matrix_methods::index::get(
                            c,
                            value,
                            &Value::Tuple(vec![Value::integer(i.into()), Value::integer(j.into())]),
                        )?;
                        crate::objects::to_expr(c, &entry)?
                            .ok_or_else(|| Error::Type("matrix scalar expected".into()))
                    },
                    |entry| match apply(entry)? {
                        Value::Expr(e) => Ok(crate::assume::ask(&e, crate::assume::Fact::Zero)),
                        image => Err(Error::Attribute(format!(
                            "'{}' object has no attribute 'is_zero'",
                            image.type_name()?
                        ))),
                    },
                )?
            };
            if let Some(error) = crate::take_pending_error() {
                return Err(error);
            }
            return Ok(Some(answer.map_or(Value::None, Value::Bool)));
        }
        truth(&bound[0])?
    } else {
        if method {
            bind_method(c, "MatrixBase.is_diagonal", &[], args, kw)?;
        }
        true
    };
    let matrix = value.snapshot()?;
    let answer = if name == "is_Identity" {
        bela_matrices::expressions::special::is_identity(&bela_core::matrix_node::from_matrix(
            c, &matrix,
        ))
    } else {
        c.matrix_structure(
            &matrix,
            Structure::from_name(name, simplify).expect("recognized predicate"),
        )
    };
    if let Some(error) = crate::take_pending_error() {
        return Err(error);
    }
    if !method && (!args.is_empty() || !kw.is_empty()) {
        return Err(Error::Type(format!(
            "'{}' object is not callable",
            if answer.is_some() { "bool" } else { "NoneType" }
        )));
    }
    Ok(Some(answer.map_or(Value::None, Value::Bool)))
}
