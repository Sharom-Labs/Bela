//! Shared-table operations of `sympy.simplify.cse_main` and related.
//!
//! Scaffolded by `just new-op`; registered by `register_ops!` below.

#![allow(clippy::unnecessary_wraps)]

use crate::bind::Args;
use crate::context::Ctx;
use crate::error::Result;
use crate::object::class::ClassSpec;
use crate::object::{attr, base, dict, generator, iter, list, slot, sort};
use crate::op::{Op, Ty, pos};
use crate::value::Value;
use bela_core::Error;

pub const MODULE: &str = "sympy.simplify.cse_main";
crate::register_classes! { CLASS, }
pub static CLASS: ClassSpec = ClassSpec {
    key: "sympy.simplify.cse_main.FuncArgTracker",
    name: "FuncArgTracker",
    module: MODULE,
    properties: &[],
    methods: &[
        &FUNCARGTRACKER_DUNDER_INIT,
        &FUNCARGTRACKER_GET_ARGS_IN_VALUE_ORDER,
        &FUNCARGTRACKER_GET_OR_ADD_VALUE_NUMBER,
        &super::arg_tracker25::FUNCARGTRACKER_STOP_ARG_TRACKING,
    ],
};

/// CPython 3.14 decorates an unhashable-key failure at the dictionary boundary.
pub fn dictionary_key_error(error: crate::error::NativeError) -> crate::error::NativeError {
    if bela_core::cpython::minor() >= 14
        && let crate::error::NativeError::Core(Error::Type(message)) = &error
        && let Some(kind) = message
            .strip_prefix("unhashable type: '")
            .and_then(|s| s.strip_suffix('\''))
    {
        return Error::Type(format!("cannot use '{kind}' as a dict key ({message})")).into();
    }
    error
}

pub fn fresh_list(c: &Ctx<'_>, items: Vec<Value>) -> Result<Value> {
    if c.host.exports_containers() {
        c.host.list_value(&Value::List(items))
    } else {
        Ok(Value::Shared(list::new(items).object()))
    }
}
pub enum Appender {
    Native(list::State),
    Runtime(Value),
}

/// Resolve the method before evaluating its argument; bare canonical lists
/// use their existing storage primitive, while runtime overrides stay live.
pub fn appender(c: &Ctx<'_>, value: &Value) -> Result<Appender> {
    if crate::object::instance::of(value).is_none()
        && let Some(state) = list::of(value)
        && list::host(&state)?.is_none()
    {
        return Ok(Appender::Native(state));
    }
    Ok(Appender::Runtime(attr::get(c, value, "append")?))
}

pub fn append(c: &Ctx<'_>, method: Appender, value: Value) -> Result<()> {
    match method {
        Appender::Native(state) => list::append(&state, value),
        Appender::Runtime(method) => {
            c.host.call_kw_preserving(&method, vec![value], vec![])?;
            Ok(())
        }
    }
}

pub fn ordered_set(c: &Ctx<'_>) -> Result<Value> {
    let spec = &super::ordered_set20::CLASS;
    let class = base::global_value(
        c,
        MODULE,
        "OrderedSet",
        Value::ClassIdentity(spec.identity()),
    )?;
    base::construct(c, &class, vec![], vec![])
}
pub fn pair(c: &Ctx<'_>, value: &Value) -> Result<(Value, Value)> {
    let it = iter::of(c, value)?;
    let first = c.host.next_object(&it)?.ok_or_else(|| {
        Error::InvalidArgument("not enough values to unpack (expected 2, got 0)".into())
    })?;
    let second = c.host.next_object(&it)?.ok_or_else(|| {
        Error::InvalidArgument("not enough values to unpack (expected 2, got 1)".into())
    })?;
    if c.host.next_object(&it)?.is_some() {
        return Err(Error::InvalidArgument("too many values to unpack (expected 2)".into()).into());
    }
    Ok((first, second))
}

/// `__init__(self, funcs)`
pub static FUNCARGTRACKER_DUNDER_INIT: Op = Op::method(
    "FuncArgTracker.__init__",
    "sympy.simplify.cse_main.FuncArgTracker.__init__",
    "FuncArgTracker",
    &[pos("self", Ty::Any), pos("funcs", Ty::Any)],
    Ty::Any,
    funcargtracker_dunder_init,
)
.borrow_objects();

pub fn funcargtracker_dunder_init(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let this = a.value(0);
    let numbers = if c.host.exports_containers() {
        c.host.dictionary(vec![])?
    } else {
        Value::Shared(dict::new(dict::Flavor::Dict).object())
    };
    attr::set(c, &this, "value_numbers", numbers)?;
    for field in ["value_number_to_value", "arg_to_funcset", "func_to_argset"] {
        attr::set(c, &this, field, fresh_list(c, vec![])?)?;
    }
    let enumerate = base::global_value(c, MODULE, "enumerate", Value::Builtin("enumerate"))?;
    let enumerated = if matches!(enumerate, Value::Builtin(_)) {
        let it = iter::of(c, &a.value(1))?;
        let mut index = 0_i64;
        generator::generator(vec![it], move |c, locals| {
            let Some(value) = c.host.next_object(&locals[0])? else {
                return Ok(None);
            };
            let pair = Value::Tuple(vec![Value::int(index), value]);
            index += 1;
            Ok(Some(pair))
        })
    } else {
        c.host
            .call_kw_preserving(&enumerate, vec![a.value(1)], vec![])?
    };
    let it = iter::of(c, &enumerated)?;
    while let Some(item) = c.host.next_object(&it)? {
        let (func_i, func) = pair(c, &item)?;
        let argset = ordered_set(c)?;
        let args = attr::get(c, &func, "args")?;
        let args = iter::of(c, &args)?;
        while let Some(arg) = c.host.next_object(&args)? {
            let number = attr::call(c, &this, "get_or_add_value_number", vec![arg])?;
            attr::call(c, &argset, "add", vec![number.clone()])?;
            let inverse = attr::get(c, &this, "arg_to_funcset")?;
            let funcs = slot::get_item(c, &inverse, &number)?;
            attr::call(c, &funcs, "add", vec![func_i.clone()])?;
        }
        let sets = attr::get(c, &this, "func_to_argset")?;
        append(c, appender(c, &sets)?, argset)?;
    }
    Ok(Value::None)
}

/// `get_args_in_value_order(self, argset)`
pub static FUNCARGTRACKER_GET_ARGS_IN_VALUE_ORDER: Op = Op::method(
    "FuncArgTracker.get_args_in_value_order",
    "sympy.simplify.cse_main.FuncArgTracker.get_args_in_value_order",
    "FuncArgTracker",
    &[pos("self", Ty::Any), pos("argset", Ty::Any)],
    Ty::Any,
    funcargtracker_get_args_in_value_order,
)
.borrow_objects();

pub fn funcargtracker_get_args_in_value_order(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let function = base::global_value(c, MODULE, "sorted", Value::Builtin("sorted"))?;
    let sorted = if matches!(function, Value::Builtin(_)) {
        sort::sorted(c, &a.value(1), None, None)?
    } else {
        c.host
            .call_kw_preserving(&function, vec![a.value(1)], vec![])?
    };
    let it = iter::of(c, &sorted)?;
    let mut values = vec![];
    while let Some(index) = c.host.next_object(&it)? {
        let table = attr::get(c, &a.value(0), "value_number_to_value")?;
        values.push(slot::get_item(c, &table, &index)?);
    }
    fresh_list(c, values)
}

/// `get_or_add_value_number(self, value)`
pub static FUNCARGTRACKER_GET_OR_ADD_VALUE_NUMBER: Op = Op::method(
    "FuncArgTracker.get_or_add_value_number",
    "sympy.simplify.cse_main.FuncArgTracker.get_or_add_value_number",
    "FuncArgTracker",
    &[pos("self", Ty::Any), pos("value", Ty::Any)],
    Ty::Any,
    funcargtracker_get_or_add_value_number,
)
.borrow_objects();

pub fn funcargtracker_get_or_add_value_number(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let this = a.value(0);
    let len = base::global_value(c, MODULE, "len", Value::Builtin("len"))?;
    let numbers = attr::get(c, &this, "value_numbers")?;
    let size = if matches!(len, Value::Builtin(_)) {
        Value::int(slot::len(c, &numbers)? as i64)
    } else {
        c.host.call_kw_preserving(&len, vec![numbers], vec![])?
    };
    let numbers = attr::get(c, &this, "value_numbers")?;
    let number = if !c.host.exports_containers()
        && crate::object::instance::of(&numbers).is_none()
        && let Some(state) = dict::of(&numbers)
    {
        if let Some(host) = dict::host(&state)? {
            host.call("setdefault", vec![a.value(1), size.clone()])?
        } else {
            let marker = Value::Shared(list::new(vec![]).object());
            let found =
                dict::get(c, &state, &a.value(1), marker.clone()).map_err(dictionary_key_error)?;
            if c.host.same_object(&found, &marker) {
                dict::set_item(c, &state, a.value(1), size.clone())
                    .map_err(dictionary_key_error)?;
                size.clone()
            } else {
                found
            }
        }
    } else {
        attr::call(c, &numbers, "setdefault", vec![a.value(1), size.clone()])?
    };
    if c.host.eq(&number, &size)? {
        let values = attr::get(c, &this, "value_number_to_value")?;
        append(c, appender(c, &values)?, a.value(1))?;
        let inverse = attr::get(c, &this, "arg_to_funcset")?;
        let method = appender(c, &inverse)?;
        let set = ordered_set(c)?;
        append(c, method, set)?;
    }
    Ok(number)
}

crate::register_ops! {
    FUNCARGTRACKER_DUNDER_INIT,
    FUNCARGTRACKER_GET_ARGS_IN_VALUE_ORDER,
    FUNCARGTRACKER_GET_OR_ADD_VALUE_NUMBER,
}
