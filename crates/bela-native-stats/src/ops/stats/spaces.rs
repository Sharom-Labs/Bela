//! Probability-space queries return ordinary expressions or domain records.
use crate::op::{pos, varkw};
use crate::{Args, Ctx, Op, Result, Ty, Value};
use bela_stats::prelude::PspaceContext as _;
#[allow(unused_imports)]
use bela_stats::prelude::*;

fn query(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let ps = ctx.sympify_expr(&a.value(0))?;
    let source = a.value(1);
    let condition = ctx.sympify_expr(&source)?;
    let result = match a.op.name.rsplit('.').next().unwrap() {
        "probability" => {
            // These methods do not sympify a raw bool before reading lhs or
            // xreplace; preserve the distinction from a symbolic BooleanAtom.
            if matches!(source, Value::Bool(_))
                && matches!(
                    a.op.receiver,
                    Some("ContinuousPSpace" | "IndependentProductPSpace")
                )
            {
                return Err(bela_core::Error::Attribute(
                    "'bool' object has no attribute 'lhs'".into(),
                )
                .into());
            }
            let result = ctx
                .core
                .pspace_probability(&ps, &condition)
                .map_err(|error| {
                    if let bela_core::Error::Attribute(message) = &error {
                        let class = match condition.node() {
                            bela_core::Node::Special(bela_core::Special::True) => {
                                Some("BooleanTrue")
                            }
                            bela_core::Node::Special(bela_core::Special::False) => {
                                Some("BooleanFalse")
                            }
                            _ => None,
                        };
                        if let Some(class) = class {
                            return bela_core::Error::Attribute(
                                message.replace("BooleanAtom", class),
                            );
                        }
                    }
                    error
                })?;
            if matches!(source, Value::Bool(false))
                && matches!(
                    a.op.receiver,
                    Some("FinitePSpace" | "SingleFinitePSpace" | "ProductFinitePSpace")
                )
            {
                return Err(bela_core::Error::Attribute(
                    "'bool' object has no attribute 'xreplace'".into(),
                )
                .into());
            }
            if a.op.receiver == Some("ContinuousPSpace")
                && !a.varkw.is_empty()
                && {
                    // The fallback reconstructs a univariate space and drops
                    // kwargs; only where's direct branch forwards them.
                    let rvs = bela_stats::random_symbols(&condition);
                    rvs.len() == 1 && ctx.core.pspace_values(&ps)?.contains(&rvs[0])
                }
                && bela_core::traverse::post_order(std::slice::from_ref(&result))
                    .iter()
                    .any(|e| {
                        matches!(
                            e.node(),
                            bela_core::Node::Compound(
                                bela_core::Compound::Integral
                                    | bela_core::Compound::NonElementaryIntegral,
                                _
                            )
                        )
                    })
            {
                return Err(bela_core::Error::Type(format!(
                    "Basic.__new__() got an unexpected keyword argument '{}'",
                    a.varkw[0].0
                ))
                .into());
            }
            result
        }
        "where" => {
            if a.op.receiver == Some("FinitePSpace") && matches!(source, Value::Bool(true)) {
                ctx.core.pspace_domain(&ps)?
            } else {
                ctx.core.pspace_where(&ps, &condition)?
            }
        }
        "conditional_space" => {
            if matches!(source, Value::Bool(_))
                && matches!(a.op.receiver, Some("FinitePSpace" | "SingleFinitePSpace"))
            {
                ctx.core.pspace_probability(&ps, &condition)?;
                let (class, member) = if matches!(source, Value::Bool(false)) {
                    ("bool".to_owned(), "xreplace")
                } else {
                    (
                        bela_core::order::class_name(&ctx.core.pspace_domain(&ps)?).to_owned(),
                        "_test",
                    )
                };
                return Err(bela_core::Error::Attribute(format!(
                    "'{class}' object has no attribute '{member}'"
                ))
                .into());
            }
            ctx.core.pspace_conditional_space(&ps, &condition)?
        }
        _ => unreachable!(),
    };
    Ok(Value::Expr(result))
}
macro_rules! space_queries {
 ($($id:ident,$owner:literal,$method:literal,$home:literal,[$($extra:expr),*];)*)=>{$(
  pub static $id:Op=Op::method(concat!($owner,".",$method),concat!("sympy.stats.",$home,".",$owner,".",$method),$owner,&[pos("self",Ty::Any),pos("condition",Ty::Any),$($extra),*],Ty::Any,query);
 )*}
}
space_queries! {
 CONTINUOUS_PROBABILITY,"ContinuousPSpace","probability","crv",[varkw("kwargs")];
 DISCRETE_PROBABILITY,"DiscretePSpace","probability","drv",[];
 FINITE_PROBABILITY,"FinitePSpace","probability","frv",[];
 PRODUCT_FINITE_PROBABILITY,"ProductFinitePSpace","probability","frv",[];
 SINGLE_FINITE_PROBABILITY,"SingleFinitePSpace","probability","frv",[];
 PRODUCT_PROBABILITY,"IndependentProductPSpace","probability","rv",[varkw("kwargs")];
 CONTINUOUS_WHERE,"ContinuousPSpace","where","crv",[];
 DISCRETE_WHERE,"DiscretePSpace","where","drv",[];
 FINITE_WHERE,"FinitePSpace","where","frv",[];
 DISCRETE_CONDITIONAL,"DiscretePSpace","conditional_space","drv",[];
 FINITE_CONDITIONAL,"FinitePSpace","conditional_space","frv",[];
 SINGLE_FINITE_CONDITIONAL,"SingleFinitePSpace","conditional_space","frv",[];
}
