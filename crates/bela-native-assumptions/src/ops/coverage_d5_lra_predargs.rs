//! Predicates and their immediate arguments from live EncodedCNF encoding keys.
use crate::object::{attr, base, iter, set};
use crate::op::{Op, Ty, pos};
use crate::{Args, Ctx, Result, Value};

const MODULE: &str = "sympy.assumptions.lra_satask";

pub static GET_ALL_PRED_AND_EXPR_FROM_ENC_CNF: Op = Op::function(
    "get_all_pred_and_expr_from_enc_cnf",
    "sympy.assumptions.lra_satask.get_all_pred_and_expr_from_enc_cnf",
    &[pos("enc_cnf", Ty::Any)],
    Ty::Any,
    get_all_pred_and_expr_from_enc_cnf,
)
.borrow_objects();

crate::register_ops! { GET_ALL_PRED_AND_EXPR_FROM_ENC_CNF, }

fn empty_set(c: &Ctx<'_>) -> Result<Value> {
    let constructor = base::global_value(c, MODULE, "set", Value::Builtin("set"))?;
    if matches!(constructor, Value::Builtin("set")) {
        return Ok(Value::Shared(set::new(c, set::Flavor::Set)?.object()));
    }
    base::construct(c, &constructor, vec![], vec![])
}

fn is_applied(c: &Ctx<'_>, value: &Value) -> Result<bool> {
    if !c.host.exports_containers() {
        return Ok(
            matches!(value, Value::Expr(e) if bela_core::predicate::as_applied(e).is_some()),
        );
    }
    let function = base::global_value(c, MODULE, "isinstance", Value::Builtin("isinstance"))?;
    let class = c.host.module_namespace_value(
        MODULE,
        "AppliedPredicate",
        Value::Class("AppliedPredicate".into()),
    )?;
    let result = base::construct(c, &function, vec![value.clone(), class], vec![])?;
    c.truthy(&result)
}

fn arguments(c: &Ctx<'_>, value: &Value) -> Result<Value> {
    if !c.host.exports_containers()
        && let Value::Expr(e) = value
        && let Some((_, arguments)) = bela_core::predicate::as_applied(e)
    {
        return Ok(Value::Tuple(
            arguments.iter().cloned().map(Value::Expr).collect(),
        ));
    }
    attr::get(c, value, "arguments")
}

fn get_all_pred_and_expr_from_enc_cnf(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let all_exprs = empty_set(c)?;
    let all_pred = empty_set(c)?;
    let encoding = attr::get(c, &a.value(0), "encoding")?;
    let keys = attr::call(c, &encoding, "keys", vec![])?;
    let iterator = iter::of(c, &keys)?;
    loop {
        let next = match &iterator {
            Value::Iter(next) => (next.lock().map_err(crate::object::poisoned)?)()?,
            _ => c.host.next_object(&iterator)?,
        };
        let Some(pred) = next else { break };
        if is_applied(c, &pred)? {
            attr::call(c, &all_pred, "add", vec![pred.clone()])?;
            let arguments = arguments(c, &pred)?;
            attr::call(c, &all_exprs, "update", vec![arguments])?;
        }
    }
    Ok(Value::Tuple(vec![all_pred, all_exprs]))
}
