//! Element equality inside containers: CPython's identity shortcut, then
//! content equality through engine containers at every depth, then the
//! host's `==` with truth conversion.
use crate::{Ctx, Result, Value};

pub fn equal(c: &Ctx<'_>, a: &Value, b: &Value) -> Result<bool> {
    if let (Value::Shared(x), Value::Shared(y)) = (a, b)
        && x.is(y)
    {
        return Ok(true);
    }
    if c.host.same_object(a, b) {
        return Ok(true);
    }
    if let Some(result) = owner_compare(c, a, b, crate::payload::CompareOp::Eq)? {
        return c.host.truthy(&result);
    }
    // An explicitly supplied equality slot takes precedence over an
    // inherited builtin part, including when nested in another container.
    if super::key::defines_eq(a) || super::key::defines_eq(b) {
        return c.host.truthy(&rich_equal(c, a, b)?);
    }
    // Normalize wire containers at each nesting level, retaining the ordinary
    // identity shortcut above for elements shared by two containers.
    if matches!(a, Value::List(_) | Value::Dict(_)) || matches!(b, Value::List(_) | Value::Dict(_))
    {
        return c.host.truthy(&rich_equal(c, a, b)?);
    }
    if let (Value::Tuple(left), Value::Tuple(right)) = (a, b) {
        for (x, y) in left.iter().zip(right) {
            if !equal(c, x, y)? {
                return Ok(false);
            }
        }
        return Ok(left.len() == right.len());
    }
    // A subclass without its own equality compares as its builtin part.
    let (pa, pb) = (super::instance::base(a)?, super::instance::base(b)?);
    if pa.is_some() || pb.is_some() {
        let (x, y) = (
            pa.unwrap_or_else(|| a.clone()),
            pb.unwrap_or_else(|| b.clone()),
        );
        return equal(c, &x, &y);
    }
    match (super::list::of(a), super::list::of(b)) {
        (Some(x), Some(y)) => return super::list::equal(c, &x, &y),
        (Some(_), None) | (None, Some(_)) => {
            if matches!(a, Value::Foreign(_)) || matches!(b, Value::Foreign(_)) {
                return c.host.eq(a, b);
            }
            return Ok(false);
        }
        _ => {}
    }
    match (super::dict::of(a), super::dict::of(b)) {
        (Some(x), Some(y)) => return super::dict::equal(c, &x, &y),
        (Some(_), None) | (None, Some(_)) => {
            if matches!(a, Value::Foreign(_)) || matches!(b, Value::Foreign(_)) {
                return c.host.eq(a, b);
            }
            return Ok(false);
        }
        _ => {}
    }
    match (super::set::of(a), super::set::of(b)) {
        (Some(x), Some(y)) => return super::set::equal(c, &x, &y),
        (Some(_), None) | (None, Some(_)) => return Ok(false),
        _ => {}
    }
    if super::key::basic_equal(a, b) {
        return Ok(true);
    }
    // Basic-backed instances, Native or Hosted: `Basic.__eq__` by node (the
    // node carries the class).
    // (Not for a class with its own `__eq__`, a content key: A2.4.)
    if super::instance::of(a).is_some()
        && super::instance::of(b).is_some()
        && !super::key::defines_eq(a)
        && !super::key::defines_eq(b)
        && let (Some(x), Some(y)) = (a.to_expr(), b.to_expr())
    {
        return Ok(x == y);
    }
    if super::instance::of(a).is_some() || super::instance::of(b).is_some() {
        return c.host.truthy(&rich_equal(c, a, b)?);
    }
    if let (Value::Shared(_), Value::Shared(_)) = (a, b) {
        // Instances without `__eq__`: identity (already checked).
        return Ok(false);
    }
    c.host.eq(a, b)
}

/// Owner protocols precede inherited mathematical metadata. A declined slot
/// leaves the ordinary source/runtime dispatch intact, including its result.
fn owner_compare(
    c: &Ctx<'_>,
    a: &Value,
    b: &Value,
    op: crate::payload::CompareOp,
) -> Result<Option<Value>> {
    // Runtime objects retain their reflected-slot ordering.
    if matches!(a, Value::Foreign(_)) || matches!(b, Value::Foreign(_)) {
        return Ok(None);
    }
    for (left, right) in [(a, b), (b, a)] {
        if let Some(result) = crate::payload::compare(c, left, right, op)
            && let crate::payload::Attempt::Handled(value) = result?
            && !matches!(value, Value::NotImplemented)
        {
            return Ok(Some(value));
        }
    }
    Ok(None)
}

/// Implicit `a == b`, without container identity shortcuts or truth coercion.
/// Native special methods come from the class, never the instance dictionary.
pub fn rich_equal(c: &Ctx<'_>, a: &Value, b: &Value) -> Result<Value> {
    if let Some(result) = owner_compare(c, a, b, crate::payload::CompareOp::Eq)? {
        return Ok(result);
    }
    // A runtime comparison can return an arbitrary object. Do not funnel
    // opaque operands through container equality's boolean conversion.
    if matches!(a, Value::Foreign(_)) || matches!(b, Value::Foreign(_)) {
        return c.host.rich_compare("==", a, b);
    }
    // Wire containers and authoritative builtin owners have the same value
    // equality. Explicit subclass slots still precede their builtin parts.
    if !super::key::defines_eq(a) && !super::key::defines_eq(b) {
        let left = super::instance::base(a)?.unwrap_or_else(|| a.clone());
        let right = super::instance::base(b)?.unwrap_or_else(|| b.clone());
        let container = |v: &Value| {
            matches!(v, Value::List(_) | Value::Dict(_))
                || super::list::of(v).is_some()
                || super::dict::of(v).is_some()
        };
        if container(&left) || container(&right) {
            let owned = |v: Value| -> Result<Value> {
                match v {
                    Value::List(items) => Ok(Value::Shared(super::list::new(items).object())),
                    Value::Dict(items) => {
                        let state = super::dict::new(super::dict::Flavor::Dict);
                        for (key, value) in items {
                            super::dict::set_item(c, &state, key, value)?;
                        }
                        Ok(Value::Shared(state.object()))
                    }
                    other => Ok(other),
                }
            };
            return equal(c, &owned(left)?, &owned(right)?).map(Value::Bool);
        }
    }
    let mut specs = [None, None];
    for (i, value) in [a, b].into_iter().enumerate() {
        if let Some(state) = super::instance::of(value) {
            if super::instance::view(&state)?.is_some() {
                return c.host.rich_compare("==", a, b);
            }
            specs[i] = Some(super::instance::spec(&state)?);
        }
    }
    if specs.iter().all(Option::is_none) {
        // Mathematical leaves publish their Source methods through the same
        // attribute protocol. Honour those slots before primitive equality:
        // two independently projected DMP values, for example, are not two
        // unrelated objects merely because they have no instance dictionary.
        for (left, right) in [(a, b), (b, a)] {
            if let Some(result) =
                super::value::call(c, left, "__eq__", vec![right.clone()], vec![])?
                && !matches!(result, Value::NotImplemented)
            {
                return Ok(result);
            }
        }
        return equal(c, a, b).map(Value::Bool);
    }
    let reverse_first = match specs {
        [Some(left), Some(right)] => {
            !std::ptr::eq(left, right)
                && super::class::mro(right).any(|base| std::ptr::eq(base, left))
        }
        _ => false,
    };
    let order = if reverse_first { [1, 0] } else { [0, 1] };
    for i in order {
        if let Some(spec) = specs[i]
            && let Some(op) = super::class::find_method(spec, "__eq__")
        {
            let (left, right) = if i == 0 { (a, b) } else { (b, a) };
            let result = super::attr::invoke(c, op, left.clone(), vec![right.clone()])?;
            if !matches!(result, Value::NotImplemented) {
                return Ok(result);
            }
        }
    }
    Ok(Value::Bool(
        super::key::basic_equal(a, b) || c.host.same_object(a, b),
    ))
}

/// Implicit `a != b` (G31, `_NamedMixin` names): a native class's
/// registered `__ne__` (reflected first for a subclass on the right, as
/// CPython orders it), else `object.__ne__`, the inverse of `==`'s
/// dispatch ([`rich_equal`]).
pub fn rich_not_equal(c: &Ctx<'_>, a: &Value, b: &Value) -> Result<Value> {
    if let Some(result) = owner_compare(c, a, b, crate::payload::CompareOp::Ne)? {
        return Ok(result);
    }
    let mut specs = [None, None];
    for (i, value) in [a, b].into_iter().enumerate() {
        if let Some(state) = super::instance::of(value) {
            if super::instance::view(&state)?.is_some() {
                return c.host.rich_compare("!=", a, b);
            }
            specs[i] = Some(super::instance::spec(&state)?);
        }
    }
    if specs.iter().all(Option::is_none) {
        // Foreign operands can define __ne__ independently of __eq__.
        // Preserve its result and exception identity through the host.
        if matches!(a, Value::Foreign(_)) || matches!(b, Value::Foreign(_)) {
            return c.host.rich_compare("!=", a, b);
        }
        return equal(c, a, b).map(|e| Value::Bool(!e));
    }
    let reverse_first = match specs {
        [Some(left), Some(right)] => {
            !std::ptr::eq(left, right)
                && super::class::mro(right).any(|base| std::ptr::eq(base, left))
        }
        _ => false,
    };
    let order = if reverse_first { [1, 0] } else { [0, 1] };
    for i in order {
        if let Some(spec) = specs[i]
            && let Some(op) = super::class::find_method(spec, "__ne__")
        {
            let (left, right) = if i == 0 { (a, b) } else { (b, a) };
            let result = super::attr::invoke(c, op, left.clone(), vec![right.clone()])?;
            if !matches!(result, Value::NotImplemented) {
                return Ok(result);
            }
        }
    }
    let eq = rich_equal(c, a, b)?;
    Ok(Value::Bool(!c.host.truthy(&eq)?))
}

#[cfg(test)]
#[path = "compare/snapshot_tests.rs"]
mod snapshot_tests;

#[cfg(test)]
#[path = "compare/wire_equality_tests.rs"]
mod wire_equality_tests;
