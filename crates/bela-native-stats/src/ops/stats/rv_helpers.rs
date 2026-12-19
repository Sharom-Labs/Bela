//! RV rewriting and independence/reduction helpers over existing kernels.
use crate::context::readers::list;
use crate::op::{Lit, opt, pos};
use crate::{Op, Ty, Value};
use bela_core::Compound;
use bela_core::Error;
use bela_stats::StatsClass as C;
use bela_stats::class_of;
use bela_stats::prelude::QueryContext as _;
use bela_stats::prelude::RootContext as _;
#[allow(unused_imports)]
use bela_stats::prelude::*;
use bela_stats::random_symbols;

pub static PSPACE_INDEPENDENT: Op = Op::function(
    "pspace_independent",
    "sympy.stats.rv.pspace_independent",
    &[pos("a", Ty::Any), pos("b", Ty::Any)],
    Ty::Any,
    |ctx, a| {
        Ok(ctx
            .core
            .pspace_independent(
                &ctx.sympify_expr(&a.value(0))?,
                &ctx.sympify_expr(&a.value(1))?,
            )?
            .map(Value::Bool)
            .unwrap_or(Value::None))
    },
);
pub static RV_SUBS: Op = Op::function(
    "rv_subs",
    "sympy.stats.rv.rv_subs",
    &[pos("expr", Ty::Any), opt("symbols", Ty::Any, Lit::None)],
    Ty::Any,
    |ctx, a| {
        let symbols = a.value(1);
        if !symbols.is_none() && !ctx.truthy(&symbols)? {
            return Ok(a.value(0));
        }
        let expr = ctx.sympify_expr(&a.value(0))?;
        let vars = if symbols.is_none() {
            let vars = random_symbols(&expr);
            if vars.is_empty() {
                return Ok(a.value(0));
            }
            vars
        } else {
            let values = list(ctx, &symbols)?;
            let mut vars = vec![];
            for v in values {
                let rv = ctx.sympify_expr(&v)?;
                if !matches!(
                    class_of(&rv),
                    Some(
                        C::RandomSymbol
                            | C::JointRandomSymbol
                            | C::RandomIndexedSymbol
                            | C::RandomMatrixSymbol
                    )
                ) {
                    return Err(Error::Attribute(format!(
                        "'{}' object has no attribute 'symbol'",
                        ctx.host.type_name(&v)
                    ))
                    .into());
                }
                vars.push(rv);
            }
            vars
        };
        Ok(Value::Expr(ctx.core.rv_subs(&expr, Some(&vars))?))
    },
);
pub static REDUCE: Op = Op::function(
    "reduce_rational_inequalities_wrap",
    "sympy.stats.crv.reduce_rational_inequalities_wrap",
    &[pos("condition", Ty::Any), pos("var", Ty::Any)],
    Ty::Any,
    |ctx, a| {
        let original = a.value(0);
        if !matches!(&original, Value::Expr(_)) {
            ctx.host.get_attr(&original, "is_Relational")?;
        }
        let condition = ctx.sympify_expr(&original)?;
        let active = matches!(condition.node(),bela_core::Node::Compound(k,_) if k.is_relational() || matches!(k,Compound::And|Compound::Or));
        if !active {
            return Ok(Value::None);
        }
        Ok(Value::Expr(ctx.core.reduce_rational_inequalities_wrap(
            &condition,
            &ctx.sympify_expr(&a.value(1))?,
        )?))
    },
);
