//! Recursive index substitution, preserving actual gate classes and dictionary lookup.
#[allow(unused_imports)]
use bela_physics::prelude::*;
use crate::object::{attr, base, dict, iter, slot};
use crate::op::{Op, Ty, pos};
use crate::{Args, Ctx, Result, Value};
const HOME: &str = "sympy.physics.quantum.circuitutils";
fn class(c: &Ctx<'_>, name: &'static str) -> Result<Value> {
    let fallback = if matches!(name, "dict" | "tuple") {
        Value::Builtin(name)
    } else {
        Value::Class(name.into())
    };
    let class = base::global_value(c, HOME, name, fallback)?;
    Ok(if matches!(class, Value::Builtin("dict" | "tuple")) {
        Value::Class(name.into())
    } else {
        class
    })
}
fn nominal(c: &Ctx<'_>, value: &Value, class: &Value) -> Result<bool> {
    if let Value::Class(name) = class
        && let Some(expr) = c.host.basic_expr(value)?
    {
        match name.as_ref() {
            "Gate" => {
                return Ok(bela_physics::quantum::is(
                    &expr,
                    bela_physics::quantum::QRole::Gate,
                ));
            }
            "Mul" => return Ok(matches!(expr.node(), bela_core::Node::Mul(_))),
            "Tuple" => {
                return Ok(matches!(
                    expr.node(),
                    bela_core::Node::Compound(bela_core::Compound::Tuple, _)
                ));
            }
            _ => {}
        }
    }
    c.host.instance_of(value, class)
}
fn instance(c: &Ctx<'_>, value: &Value, classes: Value) -> Result<bool> {
    let function =
        base::global_value(c, HOME, "isinstance", Value::Builtin("_real_isinstance106"))?;
    if matches!(function, Value::Builtin("_real_isinstance106")) {
        if let Value::Tuple(classes) = classes {
            for class in classes {
                if nominal(c, value, &class)? {
                    return Ok(true);
                }
            }
            return Ok(false);
        }
        nominal(c, value, &classes)
    } else {
        c.truthy(&base::construct(
            c,
            &function,
            vec![value.clone(), classes],
            vec![],
        )?)
    }
}
fn sympify_map(c: &Ctx<'_>, mapping: Value) -> Result<Value> {
    let function = base::global_value(
        c,
        HOME,
        "_sympify_qubit_map",
        Value::Builtin("_real_sympify106"),
    )?;
    if !matches!(function, Value::Builtin("_real_sympify106")) {
        return base::construct(c, &function, vec![mapping], vec![]);
    }
    let out = dict::new(dict::Flavor::Dict);
    let iterator = iter::of(c, &mapping)?;
    while let Some(key) = c.host.next_object(&iterator)? {
        let function =
            base::global_value(c, HOME, "sympify", Value::Builtin("_real_sympifier106"))?;
        let value = slot::get_item(c, &mapping, &key)?;
        let value = if matches!(function, Value::Builtin("_real_sympifier106")) {
            Value::Expr(c.sympify_expr(&value)?)
        } else {
            base::construct(c, &function, vec![value], vec![])?
        };
        dict::set_item(c, &out, key, value)?;
    }
    Ok(Value::Shared(out.object()))
}
fn recurse(c: &Ctx<'_>, sequence: Value, mapping: Value) -> Result<Value> {
    let function = base::global_value(
        c,
        HOME,
        "convert_to_real_indices",
        Value::Builtin("_real_recurse106"),
    )?;
    if matches!(function, Value::Builtin("_real_recurse106")) {
        let op = &CONVERT_TO_REAL_INDICES;
        op.run(
            c,
            &crate::bind(op, vec![sequence, mapping], Vec::<(String, Value)>::new())?,
        )
    } else {
        base::construct(c, &function, vec![sequence, mapping], vec![])
    }
}
fn rebuild(c: &Ctx<'_>, item: &Value, values: &Value) -> Result<Value> {
    if !c.host.exports_containers()
        && let Some(expr) = c.host.basic_expr(item)?
        && let Some(info) = bela_physics::quantum::registry::info(&expr)
    {
        let args = iter::items(c, values)?
            .iter()
            .map(|value| c.sympify_expr(value))
            .collect::<Result<Vec<_>>>()?;
        return Ok(Value::Expr(c.core.q_new(&info.class, args)?));
    }
    let class = attr::get(c, item, "__class__")?;
    let args = base::star_items(c, &class, values)?;
    base::construct(c, &class, args, vec![])
}
fn convert(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let mut sequence = a.value(0);
    if instance(c, &sequence, class(c, "Mul")?)? {
        sequence = attr::get(c, &sequence, "args")?;
    }
    let mapping = a.value(1);
    if !instance(c, &mapping, class(c, "dict")?)? {
        return Err(bela_core::Error::Type(format!(
            "Expected dict for qubit_map, got {}.",
            c.host.repr(&mapping)?
        ))
        .into());
    }
    let mapping = sympify_map(c, mapping)?;
    let mut result = Value::Tuple(vec![]);
    let iterator = iter::of(c, &sequence)?;
    while let Some(item) = c.host.next_object(&iterator)? {
        let mut value = if instance(c, &item, class(c, "Gate")?)? {
            recurse(c, attr::get(c, &item, "args")?, mapping.clone())?
        } else if instance(
            c,
            &item,
            Value::Tuple(vec![class(c, "tuple")?, class(c, "Tuple")?]),
        )? {
            recurse(c, item.clone(), mapping.clone())?
        } else {
            slot::get_item(c, &mapping, &item)?
        };
        if instance(c, &item, class(c, "Gate")?)? {
            value = rebuild(c, &item, &value)?;
        }
        result = crate::raw_ops::binary(c, crate::Arith::Add, &result, &Value::Tuple(vec![value]))?;
    }
    Ok(result)
}
pub static CONVERT_TO_REAL_INDICES: Op = Op::function(
    "convert_to_real_indices",
    "sympy.physics.quantum.circuitutils.convert_to_real_indices",
    &[pos("seq", Ty::Any), pos("qubit_map", Ty::Any)],
    Ty::Any,
    convert,
)
.borrow_objects();
crate::register_ops! { CONVERT_TO_REAL_INDICES }
