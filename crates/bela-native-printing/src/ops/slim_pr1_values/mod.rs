//! Mechanical builtin-container bridges. Runtime hosts retain their real
//! dictionaries; native mutation uses owned dictionary state, not snapshots.
use crate::object::{attr, base, dict};
use crate::{Ctx, Result, Value};

pub fn dictionary(c: &Ctx<'_>, items: Vec<(Value, Value)>) -> Result<Value> {
    if c.host.exports_containers() { return c.host.dictionary(items); }
    let state = dict::new(dict::Flavor::Dict);
    for (key, value) in items { dict::set_item(c, &state, key, value)?; }
    Ok(Value::Shared(state.object()))
}

pub fn mutable_dict(c: &Ctx<'_>, value: Value) -> Result<Value> {
    match value {
        Value::Dict(items) if !c.host.exports_containers() => dictionary(c, items),
        value => Ok(value),
    }
}

pub fn set_class(c: &Ctx<'_>) -> Result<Value> {
    if c.host.exports_containers() { c.host.class_of(&Value::Set(vec![])) }
    else { Ok(Value::Builtin("set")) }
}
pub fn empty_set(c: &Ctx<'_>) -> Result<Value> {
    if c.host.exports_containers() { c.host.call_kw_preserving(&set_class(c)?, vec![], vec![]) }
    else { Ok(Value::Shared(crate::object::set::new(c, crate::object::set::Flavor::Set)?.object())) }
}
pub fn list_call(c: &Ctx<'_>, name: &str, args: Vec<Value>) -> Result<Value> {
    if c.host.exports_containers() {
        let class = c.host.class_of(&Value::List(vec![]))?;
        let method = attr::get(c, &class, name)?;
        return c.host.call_kw_preserving(&method, args, vec![]);
    }
    base::call_on_class(c, base::Base::Named("builtins", "list"), name, args, vec![])
}
pub fn dict_call(c: &Ctx<'_>, name: &str, mut args: Vec<Value>) -> Result<Value> {
    if c.host.exports_containers() {
        let class = c.host.class_of(&Value::Dict(vec![]))?;
        let method = attr::get(c, &class, name)?;
        return c.host.call_kw_preserving(&method, args, vec![]);
    }
    if !c.host.exports_containers() && let Some(target) = args.first_mut() {
        *target = mutable_dict(c, target.clone())?;
        // The generic base descriptor table doesn't yet list this slot;
        // use the existing builtin storage primitive, not a new Host method.
        if name == "__delitem__" && let Some(state) = dict::of(target) {
            dict::del_item(c, &state, &args[1])?;
            return Ok(Value::None);
        }
    }
    base::call_on_class(c, base::Base::Named("builtins", "dict"), name, args, vec![])
}
