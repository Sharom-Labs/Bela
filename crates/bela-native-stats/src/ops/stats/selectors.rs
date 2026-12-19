//! Probability-space selectors and runtime RV matching.
use crate::context::readers::list;
use crate::op::{Lit, opt, pos, varargs, varkw};
use crate::{Op, Result, Ty, Value};
use num_bigint::BigInt;
use num_traits::{ToPrimitive, Zero};
use bela_core::Error;
use bela_stats::prelude::DrvContext as _;
use bela_stats::prelude::JointContext as _;
use bela_stats::prelude::PspaceContext as _;
#[allow(unused_imports)]
use bela_stats::prelude::*;

pub static EVAL_PROB: Op = Op::method(
    "DiscretePSpace.eval_prob",
    "sympy.stats.drv.DiscretePSpace.eval_prob",
    "DiscretePSpace",
    &[pos("self", Ty::Any), pos("_domain", Ty::Any)],
    Ty::Any,
    |ctx, a| {
        let Value::Expr(domain) = a.value(1) else {
            return Ok(Value::None);
        };
        Ok(ctx
            .core
            .discrete_eval_prob(&ctx.sympify_expr(&a.value(0))?, &domain)?
            .map(Value::Expr)
            .unwrap_or(Value::None))
    },
);
pub static JOINT_COMPONENT: Op = Op::method(
    "JointPSpace.component_domain",
    "sympy.stats.joint_rv.JointPSpace.component_domain",
    "JointPSpace",
    &[pos("self", Ty::Any), pos("index", Ty::Any)],
    Ty::Any,
    |ctx, a| {
        let domain = ctx.core.pspace_set(&ctx.sympify_expr(&a.value(0))?)?;
        let items = domain.args();
        let len = BigInt::from(items.len());
        let key = a.value(1);
        if let Value::Slice(s) = &key {
            let (mut i, stop, step) = s.indices(ctx, &len)?;
            let mut out = vec![];
            while if step > BigInt::zero() {
                i < stop
            } else {
                i > stop
            } {
                out.push(Value::Expr(items[i.to_usize().unwrap()].clone()));
                i += &step;
            }
            return Ok(Value::Tuple(out));
        }
        if !ctx.host.supports_index(&key)? {
            return Err(Error::Type(format!(
                "tuple indices must be integers or slices, not {}",
                ctx.host.type_name(&key)
            ))
            .into());
        }
        let mut i = ctx.host.index_integer(&key)?.to_big();
        if i.to_isize().is_none() {
            return Err(Error::Index(format!(
                "cannot fit '{}' into an index-sized integer",
                ctx.host.type_name(&key)
            ))
            .into());
        }
        if i < BigInt::zero() {
            i += len;
        }
        let e = i
            .to_usize()
            .and_then(|i| items.get(i))
            .ok_or_else(|| Error::Index("tuple index out of range".into()))?;
        Ok(Value::Expr(e.clone()))
    },
);
pub static JOINT_MARGINAL: Op = Op::method(
    "JointPSpace.marginal_distribution",
    "sympy.stats.joint_rv.JointPSpace.marginal_distribution",
    "JointPSpace",
    &[pos("self", Ty::Any), varargs("indices", Ty::Any)],
    Ty::Any,
    |ctx, a| {
        let indices = a
            .varargs
            .iter()
            .map(|v| ctx.sympify_expr(v))
            .collect::<Result<Vec<_>>>()?;
        Ok(Value::Expr(ctx.core.joint_pspace_marginal(
            &ctx.sympify_expr(&a.value(0))?,
            &indices,
        )?))
    },
);
pub static JOINT_EXPECTATION: Op = Op::method(
    "JointPSpace.compute_expectation",
    "sympy.stats.joint_rv.JointPSpace.compute_expectation",
    "JointPSpace",
    &[
        pos("self", Ty::Any),
        pos("expr", Ty::Any),
        opt("rvs", Ty::Any, Lit::None),
        opt("evaluate", Ty::Any, Lit::Bool(false)),
        varkw("kwargs"),
    ],
    Ty::Any,
    |ctx, a| {
        let vars = a.value(2);
        let vars = if ctx.truthy(&vars)? {
            Some(
                list(ctx, &vars)?
                    .iter()
                    .map(|v| ctx.sympify_expr(v))
                    .collect::<Result<Vec<_>>>()?,
            )
        } else {
            None
        };
        Ok(Value::Expr(ctx.core.pspace_compute_expectation(
            &ctx.sympify_expr(&a.value(0))?,
            &ctx.sympify_expr(&a.value(1))?,
            vars.as_deref(),
            false,
        )?))
    },
);
