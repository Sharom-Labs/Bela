//! Portable plot-argument classification; callbacks retain their source order.
use crate::object::{attr, iter, set};
use crate::op::{Op, Ty, pos, varargs};
use crate::{Args, Ctx, Result, Value};

fn builtin(c: &Ctx<'_>, value: &Value, kind: &str) -> Result<bool> {
    c.host.builtin_type_is(value, kind, false)
}
fn class(module: &str, name: &str) -> Value {
    Value::Class(format!("sympy.{module}.{name}").into())
}
fn items(c: &Ctx<'_>, value: &Value) -> Result<Vec<Value>> {
    let iterator = iter::of(c, value)?;
    let mut out = vec![];
    while let Some(item) = c.host.iter_next_object(&iterator)? {
        out.push(item);
    }
    Ok(out)
}
fn union(c: &Ctx<'_>, parts: Vec<Value>) -> Result<Value> {
    let out = set::new(c, set::Flavor::Set)?;
    for part in parts {
        let iterator = iter::of(c, &part)?;
        while let Some(item) = c.host.iter_next_object(&iterator)? {
            set::add(c, &out, item)?;
        }
    }
    Ok(Value::Shared(out.object()))
}
pub fn get_free_symbols(c: &Ctx<'_>, exprs: &Value) -> Result<Value> {
    let exprs =
        if builtin(c, exprs, "list")? || builtin(c, exprs, "tuple")? || builtin(c, exprs, "set")? {
            items(c, exprs)?
        } else {
            vec![exprs.clone()]
        };
    if exprs.iter().all(|e| c.host.is_callable(e)) {
        return union(c, vec![]);
    }
    let indexed = crate::object::base::global_value(
        c,
        "sympy_bela.tensor.indexed",
        "Indexed",
        class("tensor.indexed", "Indexed"),
    )?;
    let undef = crate::object::base::global_value(
        c,
        "sympy_bela.core.function",
        "AppliedUndef",
        class("core.function", "AppliedUndef"),
    )?;
    let mut parts = vec![];
    for e in &exprs {
        parts.push(attr::call(c, e, "atoms", vec![indexed.clone()])?);
    }
    for e in &exprs {
        parts.push(attr::call(c, e, "atoms", vec![undef.clone()])?);
    }
    let free = union(c, parts)?;
    if c.host.len_object(&free)? > 0 {
        return Ok(free);
    }
    let mut parts = vec![];
    for e in &exprs {
        parts.push(attr::get(c, e, "free_symbols")?);
    }
    union(c, parts)
}
pub fn is_range(c: &Ctx<'_>, value: &Value) -> Result<bool> {
    let tuple =
        crate::object::base::global_value(c, "sympy_bela.sympy", "Tuple", class("core.containers", "Tuple"))?;
    if !c.host.instance_of(value, &tuple)? || c.host.len_object(value)? != 3 {
        return Ok(false);
    }
    let args = attr::get(c, value, "args")?;
    for index in [1, 2] {
        let endpoint = crate::object::slot::get_item(c, &args, &Value::int(index))?;
        if builtin(c, &endpoint, "str")? || !c.truthy(&attr::get(c, &endpoint, "is_number")?)? {
            return Ok(false);
        }
    }
    Ok(true)
}
fn free_op(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    get_free_symbols(c, &a.value(0))
}
fn range_op(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    Ok(Value::Bool(is_range(c, &a.value(0))?))
}
fn unpack(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let mut ranges = vec![];
    let mut exprs = vec![];
    let mut label = Value::None;
    let mut rendering = Value::None;
    for value in &a.varargs {
        let range = is_range(c, value)?;
        if range {
            ranges.push(value.clone());
        }
        let string = builtin(c, value, "str")?;
        if string && label.is_none() {
            label = value.clone();
        }
        let dict = builtin(c, value, "dict")?;
        if dict && rendering.is_none() {
            rendering = value.clone();
        }
        if !(range || string || dict || c.host.same_object(value, &Value::None)) {
            exprs.push(value.clone());
        }
    }
    Ok(Value::Tuple(vec![
        Value::List(exprs),
        Value::List(ranges),
        label,
        rendering,
    ]))
}
static FREE: Op = Op::function(
    "slim_pl1_get_free_symbols",
    "sympy_bela._runtime.slim_pl1_get_free_symbols",
    &[pos("exprs", Ty::Any)],
    Ty::Any,
    free_op,
)
.borrow_objects();
static RANGE: Op = Op::function(
    "slim_pl1_is_range",
    "sympy_bela._runtime.slim_pl1_is_range",
    &[pos("r", Ty::Any)],
    Ty::Any,
    range_op,
)
.borrow_objects();
static UNPACK: Op = Op::function(
    "slim_pl1_unpack_args",
    "sympy_bela._runtime.slim_pl1_unpack_args",
    &[varargs("args", Ty::Any)],
    Ty::Any,
    unpack,
)
.borrow_objects();
crate::register_ops! { FREE, RANGE, UNPACK }
