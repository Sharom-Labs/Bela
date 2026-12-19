//! Domain-matrix eigenvectors assembled from existing owned native values.
#[allow(unused_imports)]
use crate::ValueExt as _;
use crate::{
    Args, Ctx, Op, Result, Value,
    op::{Lit, Ty, opt, pos},
};
#[allow(unused_imports)]
use crate::{CtxPolysExt as _, HostPolysExt as _, ValueExt as _};
use std::sync::{Arc, OnceLock};
use bela_core::{Context, Error, Expr};
use bela_polys::domain::Dom;
#[allow(unused_imports)]
use bela_polytools::prelude::*;

/// The actual persistent object represented by the signature's `_lambda`.
pub fn default_lambda(core: &Context) -> bela_core::Result<Expr> {
    static DEFAULT: OnceLock<Expr> = OnceLock::new();
    core.import(DEFAULT.get_or_init(|| {
        Context::global()
            .dummy(Some("lambda"), &[], None)
            .expect("valid default Dummy")
    }))
}

fn eigen(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let matrix = ctx
        .domain_matrix(&a.value(0))?
        .ok_or_else(|| Error::Type("expected a DomainMatrix".into()))?;
    let (rational, algebraic) =
        ctx.core
            .dom_eigenvects_with_generator(&matrix, || -> Result<Expr> {
                let Some(value) = a.given(1) else {
                    return Ok(default_lambda(ctx.core)?);
                };
                if matches!(value, Value::None) {
                    return Err(Error::Polynomial(
                        "GeneratorsNeeded: Cannot initialize from 'list' without generators".into(),
                    )
                    .into());
                }
                if ctx.string_value(value).is_some()
                    || matches!(
                        value,
                        Value::Int(_)
                            | Value::Bool(_)
                            | Value::Float(_)
                            | Value::Str(_)
                            | Value::List(_)
                            | Value::Tuple(_)
                            | Value::Dict(_)
                    )
                {
                    return Err(Error::Attribute(format!(
                        "'{}' object has no attribute 'is_commutative'",
                        ctx.host.type_name(value)
                    ))
                    .into());
                }
                ctx.sympify_expr(value)
            })?;
    let rational = rational
        .into_iter()
        .map(|r| {
            Value::Tuple(vec![
                Value::Domain(r.field.clone()),
                Value::element(&r.field, r.value),
                Value::int_u64(r.mult as u64),
                Value::DomainMatrix(Arc::new(r.basis)),
            ])
        })
        .collect();
    let algebraic = algebraic
        .into_iter()
        .map(|r| {
            Value::Tuple(vec![
                Value::Domain(Dom::FinExt(r.field)),
                Value::poly(r.minpoly, false),
                Value::int_u64(r.mult as u64),
                Value::DomainMatrix(Arc::new(r.basis)),
            ])
        })
        .collect();
    Ok(Value::Tuple(vec![
        Value::List(rational),
        Value::List(algebraic),
    ]))
}
pub static DOM_EIGENVECTS: Op = Op::function(
    "dom_eigenvects",
    "sympy.polys.matrices.eigen.dom_eigenvects",
    &[pos("A", Ty::Any), opt("l", Ty::Any, Lit::Name("_lambda"))],
    Ty::Any,
    eigen,
);
