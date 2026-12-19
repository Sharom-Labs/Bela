//! Handmade RV builders with nominal set defaults and existing density math.
use crate::{
    Ctx, Op, Result, Ty, Value, bind,
    op::{Lit, opt, pos, varkw},
};
use bela_core::Error;
use bela_core::Expr;
#[allow(unused_imports)]
use bela_sets::prelude::*;
use bela_stats::StatsClass;
use bela_stats::prelude::NewContext as _;
#[allow(unused_imports)]
use bela_stats::prelude::*;

fn relation(c: &Ctx<'_>, set: &Value, symbol: &Value) -> Result<Expr> {
    if let Value::Expr(expression) = set {
        if c.host.overrides(set, "as_relational") {
            let value = c.host.call_method_preserving(
                set,
                "as_relational",
                vec![symbol.clone()],
                vec![],
            )?;
            return c.sympify_expr(&value);
        }
        return Ok(c
            .core
            .set_as_relational(expression, &c.sympify_expr(symbol)?)?);
    }
    let function = c.host.borrow_attr(set, "as_relational")?;
    let value = if let Some((name, receiver)) = c.host.native_bound_operation(&function)? {
        let op = crate::find(name)
            .ok_or_else(|| Error::Unsupported(format!("native set relation {name}")))?;
        let args = bind::<String>(op, vec![receiver, symbol.clone()], vec![])?;
        op.run(c, &args)?
    } else {
        // A caller's replacement set protocol, not default library math.
        c.host.call_object(&function, vec![symbol.clone()])?
    };
    c.sympify_expr(&value)
}
fn handmade(c: &Ctx<'_>, a: &crate::Args, discrete: bool) -> Result<Value> {
    let symbol = a.value(0);
    let mut set = a.value(2);
    if let Value::Builtin(name) = set {
        set = Value::Expr(
            crate::op::expression_default(c.core, name)
                .ok_or_else(|| Error::Unsupported(format!("set default {name}")))??,
        );
    } else if discrete && c.host.basic_expr(&set)?.is_none() {
        set = Value::Expr(c.sympify_expr(&set)?);
    }
    let condition = relation(c, &set, &symbol)?;
    let density = c.sympify_expr(&a.value(1))?;
    let variable = c.sympify_expr(&symbol)?;
    let pdf = c.core.stats_handmade_pdf(&variable, &density, &condition)?;
    let name = c.host.borrow_attr(&symbol, "name")?;
    let stored_set = c.sympify_expr(&set)?;
    let name = crate::ops::stats::symbol_name(c, &name)?;
    let check = a
        .varkw
        .iter()
        .find(|(name, _)| name == "check")
        .map(|(_, value)| c.truthy(value))
        .transpose()?
        .unwrap_or(false);
    let class = if discrete {
        StatsClass::DiscreteDistributionHandmade
    } else {
        StatsClass::ContinuousDistributionHandmade
    };
    Ok(Value::Expr(c.core.stats_rv(
        &name,
        class,
        vec![pdf, stored_set],
        check,
    )?))
}
macro_rules! builders {
    ($($id:ident, $name:literal, $module:literal, $default:literal, $discrete:literal;)*) => {$ (
        pub static $id: Op = Op::function($name, concat!("sympy.stats.",$module,".",$name),
            &[pos("symbol",Ty::Any),pos("density",Ty::Any),opt("set",Ty::Any,Lit::Name($default)),varkw("kwargs")],
            Ty::Any,|c,a| handmade(c,a,$discrete)).borrow_objects();
    )*};
}
builders! {
    CONTINUOUS_RV, "ContinuousRV", "crv_types", "Interval(-oo, oo)", false;
    DISCRETE_RV, "DiscreteRV", "drv_types", "Integers", true;
}
