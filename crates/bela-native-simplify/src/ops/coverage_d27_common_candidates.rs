//! Source-ordered common-argument counts, including defaultdict's zero factory.
use crate::object::{attr, base, callable, dict, iter, slot};
use crate::op::{Lit, Op, Ty, opt, pos};
use crate::{Args, Arith, Ctx, Result, Value, raw_ops};
use bela_core::Error;
const MODULE: &str = "sympy.simplify.cse_main";
pub static COMMON: Op = Op::method(
    "FuncArgTracker.get_common_arg_candidates",
    "sympy.simplify.cse_main.FuncArgTracker.get_common_arg_candidates",
    "FuncArgTracker",
    &[
        pos("self", Ty::Any),
        pos("argset", Ty::Any),
        opt("min_func_i", Ty::Any, Lit::Int(0)),
    ],
    Ty::Any,
    common,
)
.borrow_objects();
pub static ZERO: Op = Op::function(
    "_cse_common_zero",
    "sympy_bela._runtime._cse_common_zero",
    &[pos("captures", Ty::Any)],
    Ty::Any,
    |_, _| Ok(Value::int(0)),
)
.borrow_objects();
crate::register_ops! { COMMON, ZERO, }
fn function(c: &Ctx<'_>, name: &'static str) -> Result<Value> {
    base::global_value(c, MODULE, name, Value::Builtin(name))
}
fn increment(c: &Ctx<'_>, map: &Value, key: &Value) -> Result<()> {
    let old = slot::get_item(c, map, key)?;
    let new = match c.host.inplace_operator("+", &old, &Value::int(1))? {
        Some(value) => value,
        None => raw_ops::binary(c, Arith::Add, &old, &Value::int(1))?,
    };
    slot::set_item(c, map, key.clone(), new)
}
fn common(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let factory = callable::function(callable::Function {
        op: &ZERO,
        captures: Value::Tuple(vec![]),
        capture_names: &[],
        defaults: vec![],
        name: "<lambda>",
        qualname: "FuncArgTracker.get_common_arg_candidates.<locals>.<lambda>",
        module: MODULE,
    });
    let count_map = if c.host.exports_containers() {
        let constructor = function(c, "defaultdict")?;
        base::construct(c, &constructor, vec![factory], vec![])?
    } else {
        Value::Shared(dict::new_default(factory).object())
    };
    let argset = a.value(1);
    if !c.truthy(&argset)? {
        return Ok(count_map);
    }
    let iterator = iter::of(c, &argset)?;
    let mut funcsets = Vec::new();
    while let Some(arg) = c.host.next_object(&iterator)? {
        let map = attr::get(c, &a.value(0), "arg_to_funcset")?;
        funcsets.push(slot::get_item(c, &map, &arg)?);
    }
    let funcsets = super::arg_tracker20::fresh_list(c, funcsets)?;
    let largest = if c.host.exports_containers() {
        let maximum = function(c, "max")?;
        let len = function(c, "len")?;
        base::construct(
            c,
            &maximum,
            vec![funcsets.clone()],
            vec![("key".into(), len)],
        )?
    } else {
        let mut best = None;
        let mut size = 0;
        for value in iter::items(c, &funcsets)? {
            let n = slot::len(c, &value)?;
            if best.is_none() || n > size {
                best = Some(value.clone());
                size = n;
            }
        }
        best.ok_or_else(|| Error::InvalidArgument("max() iterable argument is empty".into()))?
    };
    let sets_iterator = iter::of(c, &funcsets)?;
    while let Some(funcset) = c.host.next_object(&sets_iterator)? {
        if c.host.same_object(&largest, &funcset) {
            continue;
        }
        let iterator = iter::of(c, &funcset)?;
        while let Some(index) = c.host.next_object(&iterator)? {
            if c.host.compare(">=", &index, &a.value(2))? {
                increment(c, &count_map, &index)?;
            }
        }
    }
    let (smaller, larger) = if c.host.exports_containers() {
        let sorted = function(c, "sorted")?;
        let values = super::arg_tracker20::fresh_list(c, vec![largest.clone(), count_map.clone()])?;
        let len = function(c, "len")?;
        let result = base::construct(c, &sorted, vec![values], vec![("key".into(), len)])?;
        super::arg_tracker20::pair(c, &result)?
    } else {
        let left = slot::len(c, &largest)?;
        let right = slot::len(c, &count_map)?;
        if right < left {
            (count_map.clone(), largest)
        } else {
            (largest, count_map.clone())
        }
    };
    let iterator = iter::of(c, &smaller)?;
    while let Some(index) = c.host.next_object(&iterator)? {
        let count = slot::get_item(c, &count_map, &index)?;
        if c.host.compare("<", &count, &Value::int(1))? {
            continue;
        }
        if slot::contains(c, &larger, &index)? {
            increment(c, &count_map, &index)?;
        }
    }
    let items = attr::call(c, &count_map, "items", vec![])?;
    let output = if c.host.exports_containers() {
        c.host.dictionary(vec![])?
    } else {
        Value::Shared(dict::new(dict::Flavor::Dict).object())
    };
    let iterator = iter::of(c, &items)?;
    while let Some(pair) = c.host.next_object(&iterator)? {
        let (key, value) = super::arg_tracker20::pair(c, &pair)?;
        if c.host.compare(">=", &value, &Value::int(2))? {
            slot::set_item(c, &output, key, value)?;
        }
    }
    Ok(output)
}
