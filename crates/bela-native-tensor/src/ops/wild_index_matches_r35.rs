//! Wild-index matching preserves live comparisons and replacement-map methods.
use super::slim_te1_protocol::{instance, none};
use crate::object::{attr, copy, dict, slot};
use crate::op::{Lit, Op, Ty, opt, pos};
use crate::{Args, Ctx, Result, Value};
use bela_tensor::tens;

pub static MATCHES: Op = Op::method(
    "WildTensorIndex.matches",
    "sympy.tensor.tensor.WildTensorIndex.matches",
    "WildTensorIndex",
    &[
        pos("self", Ty::Any),
        pos("expr", Ty::Any),
        opt("repl_dict", Ty::Any, Lit::None),
        opt("old", Ty::Any, Lit::Bool(false)),
    ],
    Ty::Any,
    matches,
)
.borrow_objects();
crate::register_ops! { MATCHES }

fn field(c: &Ctx<'_>, object: &Value, name: &str) -> Result<Value> {
    if !c.host.exports_containers()
        && let Value::Expr(e) = object
        && tens::is_index(e)
    {
        return Ok(Value::Expr(
            e.args()[match name {
                "tensor_index_type" => 1,
                "is_up" => 2,
                _ => 3,
            }]
            .clone(),
        ));
    }
    attr::get(c, object, name)
}

fn different(c: &Ctx<'_>, left: Value, right: Value) -> Result<bool> {
    c.truthy(&c.host.rich_compare("!=", &left, &right)?)
}

fn matches(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let object = a.value(0);
    let expression = a.value(1);
    if !instance(c, &expression, "sympy.tensor.tensor", "TensorIndex")? {
        return Ok(Value::None);
    }
    if different(
        c,
        field(c, &object, "tensor_index_type")?,
        field(c, &expression, "tensor_index_type")?,
    )? {
        return Ok(Value::None);
    }
    if !c.truthy(&field(c, &object, "ignore_updown")?)?
        && different(
            c,
            field(c, &object, "is_up")?,
            field(c, &expression, "is_up")?,
        )?
    {
        return Ok(Value::None);
    }
    let replacement = a.value(2);
    let result = if none(c, &replacement) {
        Value::Shared(dict::new(dict::Flavor::Dict).object())
    } else {
        let replacement = if c.host.exports_containers() {
            replacement
        } else {
            copy::adopt_snapshot(c, replacement)?
        };
        attr::call(c, &replacement, "copy", vec![])?
    };
    slot::set_item(c, &result, object, expression)?;
    Ok(result)
}
