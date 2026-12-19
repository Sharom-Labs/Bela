//! The source reciprocal-cosine rewrite, including empty-match truth semantics.
use crate::object::{attr, base};
use crate::op::{Op, Ty, pos};
use crate::{Args, Ctx, Result, Value};
use bela_core::{Func, raw::FunctionRef};

const MODULE: &str = "sympy.integrals.manualintegrate";
static STEPS: crate::operation_ref::OperationRef =
    crate::operation_ref::OperationRef::new("integral_steps");
pub static REWRITES_RULE: Op = Op::function(
    "rewrites_rule",
    "sympy.integrals.manualintegrate.rewrites_rule",
    &[pos("integral", Ty::Any)],
    Ty::Any,
    rewrites,
)
.borrow_objects();
crate::register_ops! { REWRITES_RULE, }

fn trig(c: &Ctx<'_>, name: &'static str, kind: Func, symbol: &Value) -> Result<Value> {
    let function =
        base::global_value(c, MODULE, name, Value::Function(FunctionRef::Builtin(kind)))?;
    base::construct(c, &function, vec![symbol.clone()], vec![])
}
fn reciprocal(c: &Ctx<'_>, symbol: &Value) -> Result<Value> {
    let cosine = trig(c, "cos", Func::Cos, symbol)?;
    crate::raw_ops::true_divide(c, &Value::int(1), &cosine)
}
fn rewrites(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let pair = super::coverage_d10_bessel::unpack_pair(c, &a.value(0))?;
    let (integrand, symbol) = (&pair[0], &pair[1]);
    let matched = attr::call_lazy(c, integrand, "match", || Ok(vec![reciprocal(c, symbol)?]))?;
    if !c.truthy(&matched)? {
        return Ok(Value::None);
    }
    let rewritten = attr::call_lazy(c, integrand, "subs", || {
        Ok(vec![
            reciprocal(c, symbol)?,
            trig(c, "sec", Func::Sec, symbol)?,
        ])
    })?;
    let constructor = base::global_value(c, MODULE, "RewriteRule", Value::Builtin("RewriteRule"))?;
    let steps = base::global_value(
        c,
        MODULE,
        "integral_steps",
        Value::Builtin("integral_steps"),
    )?;
    let arguments = vec![rewritten.clone(), symbol.clone()];
    let substep = if matches!(steps, Value::Builtin("integral_steps")) {
        let op: &Op = &STEPS;
        op.run(
            c,
            &crate::bind(op, arguments, std::iter::empty::<(&str, Value)>())?,
        )?
    } else {
        base::construct(c, &steps, arguments, vec![])?
    };
    let fields = vec![integrand.clone(), symbol.clone(), rewritten, substep];
    if matches!(constructor, Value::Builtin("RewriteRule")) {
        let rule = super::manual::snapshot("RewriteRule", &fields)?;
        Ok(bela_native_integrals_support::value(std::sync::Arc::new(
            rule,
        )))
    } else {
        base::construct(c, &constructor, fields, vec![])
    }
}
