//! Normal-order evaluation through the live bracket-removal and rebuild hooks.
#[allow(unused_imports)]
use bela_physics::prelude::*;
use crate::object::{attr, base, slot};
use crate::op::{Op, Ty, pos, varkw};
use crate::{Args, Ctx, Result, Value};
use bela_core::Node;
const HOME: &str = "sympy.physics.secondquant";

fn doit(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let value = a.value(0);
    let native = if !c.host.exports_containers() {
        match &value {
            Value::Expr(expr)
                if matches!(
                    expr.node(),
                    Node::Compound(bela_physics::secondquant::head::NO, _)
                ) =>
            {
                Some(expr)
            }
            _ => None,
        }
    } else {
        None
    };
    let remove = match a.varkw.iter().find(|(name, _)| name == "remove_brackets") {
        Some((_, value)) => c.truthy(value)?,
        None => true,
    };
    if remove {
        return if let Some(expr) = native {
            Ok(c.core
                .sq_remove_brackets(expr)?
                .map(Value::Expr)
                .unwrap_or(Value::None))
        } else {
            attr::call(c, &value, "_remove_brackets", vec![])
        };
    }
    // Capture __new__ before looking up/calling the live type binding.
    // Builtin scalar/container values inherit a constructor but have no args.
    // Their terminal carrier has no __new__ attribute service; retain the
    // constructor until the subsequent args lookup reports the Source error.
    let builtin_without_args = !c.host.exports_containers()
        && matches!(
            value,
            Value::None
                | Value::NotImplemented
                | Value::Bool(_)
                | Value::Int(_)
                | Value::Float(_)
                | Value::Str(_)
                | Value::Bytes(_)
                | Value::List(_)
                | Value::Tuple(_)
                | Value::Dict(_)
                | Value::Set(_)
                | Value::FrozenSet(_)
        );
    let constructor = if native.is_some() || builtin_without_args {
        Value::Builtin("_no_new91")
    } else {
        attr::get(c, &value, "__new__")?
    };
    let ty = base::global_value(c, HOME, "type", Value::Builtin("_no_type91"))?;
    let cls = if matches!(ty, Value::Builtin("_no_type91")) {
        c.host.class_of(&value)?
    } else {
        base::construct(c, &ty, vec![value.clone()], vec![])?
    };
    let args = attr::get(c, &value, "args")?;
    let argument = slot::get_item(c, &args, &Value::Int(0.into()))?;
    let result = attr::call_kw(c, &argument, "doit", vec![], a.varkw.clone())?;
    if matches!(constructor, Value::Builtin("_no_new91")) {
        return Ok(Value::Expr(c.core.sq_no(&c.sympify_expr(&result)?)?));
    }
    base::construct(c, &constructor, vec![cls, result], vec![])
}
pub static NO_DOIT: Op = Op::method(
    "NO.doit",
    "sympy.physics.secondquant.NO.doit",
    "NO",
    &[pos("self", Ty::Any), varkw("hints")],
    Ty::Any,
    doit,
)
.borrow_objects();
crate::register_ops! { NO_DOIT }
