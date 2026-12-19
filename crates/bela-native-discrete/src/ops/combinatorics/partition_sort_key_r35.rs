//! Partition's source ordering key, with a live lexical ordering callback.
use crate::object::{attr, callable, iter, list, slot};
use crate::op::{Lit, Op, Ty, opt, pos};
use crate::{Args, Ctx, Result, Value};

const MODULE: &str = "sympy.combinatorics.partitions";
const DEFAULT: Value = Value::Builtin("Partition.sort_key.default_sort_key");
pub static SORT_KEY: Op = Op::method(
    "Partition.sort_key",
    "sympy.combinatorics.partitions.Partition.sort_key",
    "Partition",
    &[pos("self", Ty::Any), opt("order", Ty::Any, Lit::None)],
    Ty::Any,
    sort_key,
)
.borrow_objects();
crate::register_ops! { SORT_KEY, ORDER_KEY }

fn global(c: &Ctx<'_>, name: &'static str) -> Result<Value> {
    if !c.host.exports_containers() {
        return Ok(DEFAULT);
    }
    match c.host.module_namespace_value(MODULE, name, Value::None) {
        Ok(value) => Ok(value),
        Err(error)
            if c.host
                .exception_matches(&error, &Value::Class("builtins.NameError".into()))? =>
        {
            c.host.module_namespace_value("builtins", name, Value::None)
        }
        Err(error) => Err(error),
    }
}
fn key(c: &Ctx<'_>, function: &Value, value: Value, order: Option<Value>) -> Result<Value> {
    let mut args = vec![value];
    if let Some(order) = order {
        args.push(order);
    }
    if matches!(
        function,
        Value::Builtin("Partition.sort_key.default_sort_key")
    ) {
        let op = crate::find("default_sort_key").expect("shared default_sort_key");
        return c.host.call_operation(c, op, args);
    }
    c.host.call_kw_preserving(function, args, vec![])
}
pub static ORDER_KEY: Op = Op::function(
    "Partition.sort_key.<locals>.<lambda>",
    "sympy_bela._runtime.partition_order_key",
    &[pos("captures", Ty::Any), pos("w", Ty::Any)],
    Ty::Any,
    |c, a| {
        let function = global(c, "default_sort_key")?;
        let order = slot::get_item(c, &a.value(0), &Value::int(0))?;
        key(c, &function, a.value(1), Some(order))
    },
)
.borrow_objects();
fn builtin(c: &Ctx<'_>, name: &'static str) -> Result<Value> {
    c.host.module_value(MODULE, name, Value::Builtin(name))
}
fn sort_key(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let receiver = a.value(0);
    let order = a.value(1);
    let hosted = c.host.exports_containers();
    let members = if c.host.same_object(&order, &Value::None) {
        attr::get(c, &receiver, "members")?
    } else {
        // Source resolves tuple and sorted before reading self.members.
        let tuple = if hosted {
            Some(builtin(c, "tuple")?)
        } else {
            None
        };
        let sorted = if hosted {
            Some(builtin(c, "sorted")?)
        } else {
            None
        };
        let members = attr::get(c, &receiver, "members")?;
        let function = callable::function(callable::Function {
            op: &ORDER_KEY,
            captures: Value::Tuple(vec![order]),
            capture_names: &["order"],
            defaults: vec![],
            name: "<lambda>",
            qualname: "Partition.sort_key.<locals>.<lambda>",
            module: MODULE,
        });
        if let (Some(tuple), Some(sorted)) = (tuple, sorted) {
            let sorted = c.host.call_kw_preserving(
                &sorted,
                vec![members],
                vec![("key".into(), function)],
            )?;
            c.host.call_kw_preserving(&tuple, vec![sorted], vec![])?
        } else {
            let members = Value::Shared(list::new(iter::items(c, &members)?).object());
            attr::call_kw(c, &members, "sort", vec![], vec![("key".into(), function)])?;
            Value::Tuple(iter::items(c, &members)?)
        }
    };
    let tuple = if hosted {
        Some(builtin(c, "tuple")?)
    } else {
        None
    };
    let map = if hosted {
        Some(builtin(c, "map")?)
    } else {
        None
    };
    let function = global(c, "default_sort_key")?;
    let values = Value::Tuple(vec![
        attr::get(c, &receiver, "size")?,
        members,
        attr::get(c, &receiver, "rank")?,
    ]);
    if let (Some(tuple), Some(map)) = (tuple, map) {
        let mapped = c
            .host
            .call_kw_preserving(&map, vec![function, values], vec![])?;
        return c.host.call_kw_preserving(&tuple, vec![mapped], vec![]);
    }
    let mut keys = Vec::new();
    for value in iter::items(c, &values)? {
        keys.push(key(c, &function, value, None)?);
    }
    Ok(Value::Tuple(keys))
}
