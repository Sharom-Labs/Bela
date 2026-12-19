//! Native reduction reconstruction using the enclosing graph's copy memo.
#[cfg(test)]
mod tests;
use super::{CopyMemo, deep_with};
use crate::object::{attr, base, class, instance, iter, slot};
use crate::{Ctx, Result, Value};
use bela_core::Error;

pub(super) fn copy(
    c: &Ctx<'_>,
    value: &Value,
    state: &instance::State,
    mut memo: Option<&mut CopyMemo>,
) -> Result<Option<Value>> {
    let (_, spec, _) = instance::parts(state)?;
    let reducer = class::find_method(spec, "__reduce_ex__")
        .map(|op| (op, vec![Value::int(4)]))
        .or_else(|| class::find_method(spec, "__reduce__").map(|op| (op, vec![])));
    let Some((reducer, arguments)) = reducer else {
        return Ok(None);
    };
    if memo.is_none()
        && let Some(op) = class::find_method(spec, "__copy__")
    {
        return attr::invoke(c, op, value.clone(), vec![]).map(Some);
    }
    if memo.is_some() && class::find_method(spec, "__deepcopy__").is_some() {
        return Err(Error::Unsupported(
            "a class __deepcopy__ natively (it needs a runtime memo)".into(),
        )
        .into());
    }
    let reduction = attr::invoke(c, reducer, value.clone(), arguments)?;
    if matches!(reduction, Value::Str(_)) {
        return Ok(Some(value.clone()));
    }
    let Value::Tuple(parts) = reduction else {
        return Err(
            Error::Unsupported("a native reducer must return a tuple or string".into()).into(),
        );
    };
    if !(2..=5).contains(&parts.len()) {
        return Err(
            Error::Unsupported("a native reducer must return 2 to 5 elements".into()).into(),
        );
    }
    let mut arguments = iter::items(c, &parts[1])?;
    if let Some(memo) = memo.as_deref_mut() {
        arguments = arguments
            .iter()
            .map(|argument| deep_with(c, argument, memo))
            .collect::<Result<_>>()?;
    }
    let copy = base::construct(c, &parts[0], arguments, vec![])?;
    if let Some(memo) = memo.as_deref_mut() {
        memo.remember(value, copy.clone());
    }
    if let Some(state) = parts.get(2).filter(|state| !state.is_none()) {
        let state = match memo.as_deref_mut() {
            Some(memo) => deep_with(c, state, memo)?,
            None => state.clone(),
        };
        if let Some(target) = instance::of(&copy)
            && let Some(setstate) = class::find_method(instance::spec(&target)?, "__setstate__")
        {
            attr::invoke(c, setstate, copy.clone(), vec![state])?;
        } else {
            let (dictionary, slots) = match &state {
                Value::Tuple(pair) if pair.len() == 2 => (pair[0].clone(), Some(pair[1].clone())),
                _ => (state, None),
            };
            if !dictionary.is_none() {
                let target = attr::get(c, &copy, "__dict__")?;
                let keys = iter::items(c, &dictionary)?;
                for key in keys {
                    let value = slot::get_item(c, &dictionary, &key)?;
                    slot::set_item(c, &target, key, value)?;
                }
            }
            if let Some(slots) = slots.filter(|slots| !slots.is_none()) {
                for key in iter::items(c, &slots)? {
                    let value = slot::get_item(c, &slots, &key)?;
                    let name = c.string(&key, "slot")?;
                    attr::set(c, &copy, &name, value)?;
                }
            }
        }
    }
    if let Some(values) = parts.get(3).filter(|values| !values.is_none()) {
        let cursor = iter::of(c, values)?;
        while let Some(value) = c.host.next_object(&cursor)? {
            let value = match memo.as_deref_mut() {
                Some(memo) => deep_with(c, &value, memo)?,
                None => value,
            };
            attr::call(c, &copy, "append", vec![value])?;
        }
    }
    if let Some(values) = parts.get(4).filter(|values| !values.is_none()) {
        let cursor = iter::of(c, values)?;
        while let Some(pair) = c.host.next_object(&cursor)? {
            let mut key = slot::get_item(c, &pair, &Value::int(0))?;
            let mut value = slot::get_item(c, &pair, &Value::int(1))?;
            if let Some(memo) = memo.as_deref_mut() {
                key = deep_with(c, &key, memo)?;
                value = deep_with(c, &value, memo)?;
            }
            slot::set_item(c, &copy, key, value)?;
        }
    }
    Ok(Some(copy))
}
