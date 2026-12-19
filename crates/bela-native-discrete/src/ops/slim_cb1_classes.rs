//! CB1 retained runtime class identities (metadata, never mathematical state).
use std::sync::OnceLock;
use crate::{Ctx, Result, Value};

static PERM: OnceLock<Value> = OnceLock::new();
static CYCLE: OnceLock<Value> = OnceLock::new();
static GROUP: OnceLock<Value> = OnceLock::new();
static BUILTINS: OnceLock<[Value; 3]> = OnceLock::new();
pub fn remember_builtins(c: &Ctx<'_>, dict: Value, int: Value, float: Value) -> Result<()> {
    let _ = BUILTINS.set([c.host.class_metadata_value(dict)?, c.host.class_metadata_value(int)?, c.host.class_metadata_value(float)?]);
    Ok(())
}
pub fn builtin(c: &Ctx<'_>, name: &str) -> Value {
    if !c.host.exports_containers() { return Value::Class(format!("builtins.{name}").into()); }
    let index = match name { "dict" => 0, "int" => 1, "float" => 2, _ => unreachable!() };
    BUILTINS.get().map(|v| v[index].clone()).unwrap_or_else(|| Value::Class(format!("builtins.{name}").into()))
}
/// Typed dict storage iteration, bypassing a dict subclass's items/iter hooks.
/// Decode each pair before advancing, retaining dictionary-mutation errors.
pub fn dict_map<T>(c: &Ctx<'_>, value: &Value, mut f: impl FnMut(Value, Value) -> Result<T>) -> Result<Vec<T>> {
    if c.host.exports_containers() {
        let method = crate::object::attr::get(c, &builtin(c, "dict"), "items")?;
        let items = c.call_value(&method, vec![value.clone()])?;
        return super::slim_cb1_support::map_iter(c, &items, |pair| {
            let p = c.host.tuple_items(&pair)?;
            f(p[0].clone(), p[1].clone())
        });
    }
    match c.items(value)? {
        Some(crate::Items::Mapping(items)) => items.into_iter().map(|(k, v)| f(k, v)).collect(),
        _ => Err(crate::ops::combinatorics::support::type_error("expected a dict")),
    }
}
pub fn cycle(c: &Ctx<'_>, value: &Value) -> Result<bela_combinatorics::perm::cycle::Cycle> {
    let entries = dict_map(c, value, |k, v| Ok((super::slim_cb1_support::usize_(c, &k)?, super::slim_cb1_support::usize_(c, &v)?)))?;
    Ok(bela_combinatorics::perm::cycle::Cycle { entries })
}
pub fn remember_group(c: &Ctx<'_>, group: &Value) -> Result<()> {
    let _ = GROUP.set(c.host.class_metadata_value(group.clone())?);
    Ok(())
}
pub fn is_group(c: &Ctx<'_>, value: &Value) -> Result<bool> {
    if !c.host.exports_containers() {
        return Ok(crate::ops::combinatorics::group::try_group(value).is_some());
    }
    match GROUP.get() {
        Some(class) => c.host.instance_of(value, class),
        None => c.host.instance_of(value, &Value::Class("PermutationGroup".into())),
    }
}
pub fn group_class() -> Value {
    GROUP.get().cloned().unwrap_or_else(|| Value::Class("PermutationGroup".into()))
}

pub fn remember(c: &Ctx<'_>, perm: &Value, cycle: &Value) -> Result<()> {
    let perm = c.host.class_metadata_value(perm.clone())?;
    let cycle = c.host.class_metadata_value(cycle.clone())?;
    let _ = PERM.set(perm);
    let _ = CYCLE.set(cycle);
    Ok(())
}
pub fn perm_class() -> Value {
    PERM.get().cloned().unwrap_or_else(|| Value::Class("Permutation".into()))
}
pub fn is_perm(c: &Ctx<'_>, value: &Value) -> Result<bool> {
    if !c.host.exports_containers() {
        return Ok(crate::ops::combinatorics::support::try_af(c, value)?.is_some());
    }
    match PERM.get() {
        Some(class) => c.host.instance_of(value, class),
        None => Ok(crate::ops::combinatorics::support::try_af(c, value)?.is_some()),
    }
}
pub fn af(c: &Ctx<'_>, value: &Value) -> Result<Vec<usize>> {
    if !is_perm(c, value)? {
        return Err(crate::ops::combinatorics::support::type_error(format!("expected a Permutation, not {}", c.host.type_name(value))));
    }
    let state = crate::ops::slim_cb1_perm_state::state(c, value)?;
    let array = state.lock().map_err(crate::object::poisoned)?.af.clone();
    Ok(array)
}
pub fn exact_perm(c: &Ctx<'_>, value: &Value) -> Result<bool> {
    if !c.host.exports_containers() {
        return Ok(crate::ops::combinatorics::support::try_af(c, value)?.is_some());
    }
    let Some(class) = PERM.get() else { return Ok(false); };
    let actual = c.host.class_metadata_value(c.host.class_of(value)?)?;
    Ok(c.host.same_object(&actual, class))
}
pub fn is_cycle(c: &Ctx<'_>, value: &Value) -> Result<bool> {
    if matches!(value, Value::Dict(_)) { return Ok(true); }
    match CYCLE.get() {
        Some(class) => c.host.instance_of(value, class),
        None => Ok(matches!(value, Value::Dict(_))),
    }
}
pub fn expression(c: &Ctx<'_>, value: &Value) -> Result<Value> {
    Ok(c.host.basic_expr(value)?.map_or_else(|| value.clone(), Value::Expr))
}
