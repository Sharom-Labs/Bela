//! Remaining scalar/domain/compound shapes over existing probability kernels.
use crate::context::readers::list;
use crate::op::{Lit, opt, pos, varkw};
use crate::{Args, Ctx, Op, Result, Ty, Value};
use bela_core::{Error, Expr};
use bela_stats::prelude::CompoundContext as _;
use bela_stats::prelude::DomainContext as _;
use bela_stats::prelude::ErrorPropContext as _;
use bela_stats::prelude::JointContext as _;
use bela_stats::prelude::PspaceContext as _;
#[allow(unused_imports)]
use bela_stats::prelude::*;

fn optional_variables(ctx: &Ctx<'_>, value: &Value) -> Result<Option<Vec<Expr>>> {
    if value.is_none() {
        Ok(None)
    } else {
        Ok(Some(
            list(ctx, value)?
                .iter()
                .map(|v| ctx.sympify_expr(v))
                .collect::<Result<_>>()?,
        ))
    }
}
fn forwards_keywords(ctx: &Ctx<'_>, domain: &Expr, vars: Option<&[Expr]>) -> Result<bool> {
    let symbols = ctx.core.domain_symbols(domain)?;
    let vars = vars.unwrap_or(&symbols);
    Ok(match bela_stats::class_of(domain) {
        Some(
            bela_stats::StatsClass::SingleContinuousDomain
            | bela_stats::StatsClass::ConditionalContinuousDomain,
        ) => !vars.is_empty(),
        Some(bela_stats::StatsClass::ProductContinuousDomain) => {
            let mut forwards = false;
            for sub in ctx.core.domain_domains(domain) {
                let syms = ctx.core.domain_symbols(&sub)?;
                let selected = vars
                    .iter()
                    .filter(|v| syms.contains(v))
                    .cloned()
                    .collect::<Vec<_>>();
                if !selected.is_empty() {
                    forwards |= forwards_keywords(ctx, &sub, Some(&selected))?;
                }
            }
            forwards
        }
        _ => false,
    })
}
fn domain_expectation(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let raw_vars = a.value(2);
    if a.op.receiver != Some("ProductContinuousDomain")
        && !raw_vars.is_none()
        && !ctx.truthy(&raw_vars)?
    {
        return Ok(a.value(1));
    }
    let vars = optional_variables(ctx, &raw_vars)?;
    let domain = ctx.sympify_expr(&a.value(0))?;
    if let Some(vars) = &vars {
        let symbols = ctx.core.domain_symbols(&domain)?;
        if a.op.receiver == Some("ProductContinuousDomain")
            && !vars.iter().any(|v| symbols.contains(v))
        {
            return Ok(a.value(1));
        }
    }
    let expr = ctx.sympify_expr(&a.value(1))?;
    let result = ctx
        .core
        .domain_compute_expectation(&domain, &expr, vars.as_deref())?;
    if !a.varkw.is_empty() && forwards_keywords(ctx, &domain, vars.as_deref())? {
        return Err(Error::Type(format!(
            "Basic.__new__() got an unexpected keyword argument '{}'",
            a.varkw[0].0
        ))
        .into());
    }
    Ok(Value::Expr(result))
}
macro_rules! domains{
 ($($id:ident,$owner:literal;)*)=>{$(
 pub static $id:Op=Op::method(concat!($owner,".compute_expectation"),concat!("sympy.stats.crv.",$owner,".compute_expectation"),$owner,&[pos("self",Ty::Any),pos("expr",Ty::Any),opt("variables",Ty::Any,Lit::None),varkw("kwargs")],Ty::Any,domain_expectation);
 )*}
}
domains! {
 SINGLE_DOMAIN_EXPECTATION,"SingleContinuousDomain";
 PRODUCT_DOMAIN_EXPECTATION,"ProductContinuousDomain";
 CONDITIONAL_DOMAIN_EXPECTATION,"ConditionalContinuousDomain";
}
pub static VARIANCE_PROP: Op = Op::function(
    "variance_prop",
    "sympy.stats.error_prop.variance_prop",
    &[
        pos("expr", Ty::Any),
        opt("consts", Ty::Any, Lit::EmptyTuple),
        opt("include_covar", Ty::Any, Lit::Bool(false)),
    ],
    Ty::Any,
    |ctx, a| {
        let expr = ctx.sympify_expr(&a.value(0))?;
        let constants = list(ctx, &a.value(1))?
            .iter()
            .map(|v| ctx.sympify_expr(v))
            .collect::<Result<Vec<_>>>()?;
        Ok(Value::Expr(ctx.core.variance_prop(
            &expr,
            &constants,
            ctx.truthy(&a.value(2))?,
        )?))
    },
);
pub static COMPOUND_PDF: Op = Op::method(
    "CompoundDistribution.pdf",
    "sympy.stats.compound_rv.CompoundDistribution.pdf",
    "CompoundDistribution",
    &[
        pos("self", Ty::Any),
        pos("x", Ty::Any),
        opt("evaluate", Ty::Any, Lit::Bool(false)),
    ],
    Ty::Any,
    |ctx, a| {
        Ok(Value::Expr(ctx.core.compound_pdf(
            &ctx.sympify_expr(&a.value(0))?,
            &ctx.sympify_expr(&a.value(1))?,
            ctx.truthy(&a.value(2))?,
        )?))
    },
);
fn space_expectation(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let vars = a.value(2);
    let vars = if ctx.truthy(&vars)? {
        if a.op.receiver == Some("CompoundPSpace")
            && matches!(
                vars,
                Value::List(_)
                    | Value::Tuple(_)
                    | Value::Set(_)
                    | Value::FrozenSet(_)
                    | Value::Int(_)
                    | Value::Bool(_)
                    | Value::Float(_)
                    | Value::Str(_)
            )
        {
            return Err(Error::Attribute(format!(
                "'{}' object has no attribute 'subs'",
                ctx.host.type_name(&vars)
            ))
            .into());
        }
        optional_variables(ctx, &vars)?
    } else {
        None
    };
    bela_stats::with_integrate_hints(super::queries::integration_hints(ctx, a)?, || {
        Ok(Value::Expr(ctx.core.pspace_compute_expectation(
            &ctx.sympify_expr(&a.value(0))?,
            &ctx.sympify_expr(&a.value(1))?,
            vars.as_deref(),
            ctx.truthy(&a.value(3))?,
        )?))
    })
}
macro_rules! spaces{
 ($($id:ident,$owner:literal,$home:literal;)*)=>{$(
 pub static $id:Op=Op::method(concat!($owner,".compute_expectation"),concat!("sympy.stats.",$home,".",$owner,".compute_expectation"),$owner,&[pos("self",Ty::Any),pos("expr",Ty::Any),opt("rvs",Ty::Any,Lit::None),opt("evaluate",Ty::Any,Lit::Bool(false)),varkw("kwargs")],Ty::Any,space_expectation);
 )*}
}
spaces! {
 PRODUCT_SPACE_EXPECTATION,"IndependentProductPSpace","rv";
 COMPOUND_SPACE_EXPECTATION,"CompoundPSpace","compound_rv";
}
pub static MARGINALISE: Op = Op::method(
    "MarginalDistribution.marginalise_out",
    "sympy.stats.joint_rv.MarginalDistribution.marginalise_out",
    "MarginalDistribution",
    &[
        pos("self", Ty::Any),
        pos("expr", Ty::Any),
        pos("rv", Ty::Any),
    ],
    Ty::Any,
    |ctx, a| {
        Ok(Value::Expr(ctx.core.marginalise_out(
            &ctx.sympify_expr(&a.value(1))?,
            &ctx.sympify_expr(&a.value(2))?,
        )?))
    },
);
pub static MARGINAL_COMPUTE_PDF: Op = Op::method(
    "MarginalDistribution.compute_pdf",
    "sympy.stats.joint_rv.MarginalDistribution.compute_pdf",
    "MarginalDistribution",
    &[
        pos("self", Ty::Any),
        pos("expr", Ty::Any),
        pos("rvs", Ty::Any),
    ],
    Ty::Any,
    |ctx, a| {
        let source = a.value(0);
        let rvs = list(ctx, &a.value(2))?;
        if rvs.is_empty() {
            return Ok(a.value(1));
        }
        let mut expr = ctx.sympify_expr(&a.value(1))?;
        if ctx.host.overrides(&source, "marginalise_out") {
            let count = rvs.len();
            for (index, rv) in rvs.into_iter().enumerate() {
                let r = ctx.sympify_expr(&rv)?;
                if bela_stats::class_of(&r) == Some(bela_stats::StatsClass::RandomSymbol) {
                    expr = ctx.core.mul([expr, ctx.core.pspace_pdf(&r.args()[1])?])?;
                }
                let result = ctx.host.call_method_preserving(
                    &source,
                    "marginalise_out",
                    vec![Value::Expr(expr), rv],
                    vec![],
                )?;
                if index + 1 == count {
                    return Ok(result);
                }
                expr = ctx.sympify_expr(&result)?;
            }
            Ok(Value::Expr(expr))
        } else {
            let rvs = rvs
                .iter()
                .map(|v| ctx.sympify_expr(v))
                .collect::<Result<Vec<_>>>()?;
            Ok(Value::Expr(ctx.core.marginal_compute_pdf(&expr, &rvs)?))
        }
    },
)
.borrow_objects();
