//! Ordered updates of both sides of the CSE argument index.
use crate::object::{attr, base, iter, slot};
use crate::op::{Op, Ty, pos};
use crate::{Args, Ctx, Result, Value};
use bela_core::Error;
const MODULE: &str = "sympy.simplify.cse_main";
pub static UPDATE: Op = Op::method(
    "FuncArgTracker.update_func_argset",
    "sympy.simplify.cse_main.FuncArgTracker.update_func_argset",
    "FuncArgTracker",
    &[
        pos("self", Ty::Any),
        pos("func_i", Ty::Any),
        pos("new_argset", Ty::Any),
    ],
    Ty::Any,
    update,
)
.borrow_objects();
crate::register_ops! { UPDATE, }
fn difference(c: &Ctx<'_>, left: &Value, right: &Value) -> Result<Value> {
    if c.host.exports_containers() {
        c.host
            .binary_object("-", left, right)?
            .ok_or_else(|| Error::Type("unsupported argument-set difference".into()).into())
    } else {
        attr::call(c, left, "difference", vec![right.clone()])
    }
}
fn update(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let this = a.value(0);
    let index = a.value(1);
    let class = base::global_value(
        c,
        MODULE,
        "OrderedSet",
        Value::ClassIdentity(super::ordered_set20::CLASS.identity()),
    )?;
    let new_args = base::construct(c, &class, vec![a.value(2)], vec![]).map_err(|error| {
        if let crate::NativeError::Core(Error::Type(message)) = &error
            && message.starts_with("cannot use '")
            && let Some((_, inner)) = message.split_once(" as a dict key (")
            && let Some(inner) = inner.strip_suffix(')')
        {
            return Error::Type(inner.into()).into();
        }
        error
    })?;
    let old_args = slot::get_item(c, &attr::get(c, &this, "func_to_argset")?, &index)?;
    let deleted = iter::of(c, &difference(c, &old_args, &new_args)?)?;
    while let Some(arg) = c.host.next_item(&deleted)? {
        let functions = slot::get_item(c, &attr::get(c, &this, "arg_to_funcset")?, &arg)?;
        attr::call(c, &functions, "remove", vec![index.clone()])?;
    }
    let added = iter::of(c, &difference(c, &new_args, &old_args)?)?;
    while let Some(arg) = c.host.next_item(&added)? {
        let functions = slot::get_item(c, &attr::get(c, &this, "arg_to_funcset")?, &arg)?;
        attr::call(c, &functions, "add", vec![index.clone()])?;
    }
    let current = slot::get_item(c, &attr::get(c, &this, "func_to_argset")?, &index)?;
    if c.host.exports_containers() {
        attr::call(c, &current, "clear", vec![])?;
    } else {
        // MutableSet.clear's portable inherited behavior, including pop order.
        loop {
            match attr::call(c, &current, "pop", vec![]) {
                Ok(_) => {}
                Err(error) if c.host.is_key_error(&error) => break,
                Err(error) => return Err(error),
            }
        }
    }
    let current = slot::get_item(c, &attr::get(c, &this, "func_to_argset")?, &index)?;
    attr::call(c, &current, "update", vec![new_args])?;
    Ok(Value::None)
}
