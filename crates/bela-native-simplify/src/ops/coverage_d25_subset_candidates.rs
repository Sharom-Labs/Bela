//! Ordered candidate intersection over a live inverse CSE argument map.
use crate::object::{attr, base, generator, iter, slot};
use crate::op::{Lit, Op, Ty, opt, pos};
use crate::{Args, Ctx, Result, Value};
use bela_core::Error;
const MODULE: &str = "sympy.simplify.cse_main";
pub static SUBSET: Op = Op::method(
    "FuncArgTracker.get_subset_candidates",
    "sympy.simplify.cse_main.FuncArgTracker.get_subset_candidates",
    "FuncArgTracker",
    &[
        pos("self", Ty::Any),
        pos("argset", Ty::Any),
        opt("restrict_to_funcset", Ty::Any, Lit::None),
    ],
    Ty::Any,
    subset,
)
.borrow_objects();
crate::register_ops! { SUBSET, }
fn intersection(c: &Ctx<'_>, indices: Value, other: Value) -> Result<Value> {
    if c.host.exports_containers() {
        return c
            .host
            .inplace_operator("&", &indices, &other)?
            .ok_or_else(|| Error::Type("unsupported candidate intersection".into()).into());
    }
    // MutableSet.__sub__ first converts non-set iterables through _from_iterable.
    let other = if matches!(
        c.host.type_name(&other).as_str(),
        "set" | "frozenset" | "OrderedSet"
    ) {
        other
    } else {
        let iterator = iter::of(c, &other).map_err(|error| {
            if matches!(&error, crate::NativeError::Core(Error::Type(_))) {
                Error::Type(format!(
                    "unsupported operand type(s) for -: 'OrderedSet' and '{}'",
                    c.host.type_name(&other)
                ))
                .into()
            } else {
                error
            }
        })?;
        let class = attr::get(c, &indices, "__class__")?;
        base::construct(c, &class, vec![iterator], vec![]).map_err(|error| {
            // dict.fromkeys (used by OrderedSet's source constructor) does not
            // add the dictionary subscription boundary's CPython annotation.
            if let crate::NativeError::Core(Error::Type(message)) = &error
                && message.starts_with("cannot use '")
                && let Some((_, inner)) = message.split_once(" as a dict key (")
                && let Some(inner) = inner.strip_suffix(')')
            {
                return Error::Type(inner.into()).into();
            }
            error
        })?
    };
    // MutableSet.__iand__ removes the ordered difference and keeps its receiver.
    let deleted = attr::call(c, &indices, "difference", vec![other])?;
    let iterator = iter::of(c, &deleted)?;
    while let Some(value) = c.host.next_item(&iterator)? {
        attr::call(c, &indices, "discard", vec![value])?;
    }
    Ok(indices)
}
fn subset(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let this = a.value(0);
    let iarg = if c.host.exports_containers() {
        let function = base::global_value(c, MODULE, "iter", Value::Builtin("iter"))?;
        base::construct(c, &function, vec![a.value(1)], vec![])?
    } else {
        iter::of(c, &a.value(1))?
    };
    let class = base::global_value(
        c,
        MODULE,
        "OrderedSet",
        Value::ClassIdentity(super::ordered_set20::CLASS.identity()),
    )?;
    let mapping = attr::get(c, &this, "arg_to_funcset")?;
    let first = if c.host.exports_containers() {
        let function = base::global_value(c, MODULE, "next", Value::Builtin("next"))?;
        base::construct(c, &function, vec![iarg.clone()], vec![])?
    } else {
        c.host.next_item(&iarg)?.ok_or(Error::StopIteration)?
    };
    let values = slot::get_item(c, &mapping, &first)?;
    let initial = iter::of(c, &values)?;
    let values = generator::generator(vec![initial, Value::None], |c, frame| {
        let next = c.host.next_item(&frame[0])?;
        if let Some(value) = &next {
            frame[1] = value.clone();
        }
        Ok(next)
    });
    let mut indices = base::construct(c, &class, vec![values], vec![])?;
    let restrict = a.value(2);
    if !c.host.same_object(&restrict, &Value::None) && !restrict.is_none() {
        indices = intersection(c, indices, restrict)?;
    }
    let remaining = iter::of(c, &iarg)?;
    while let Some(arg) = c.host.next_item(&remaining)? {
        let mapping = attr::get(c, &this, "arg_to_funcset")?;
        let candidates = slot::get_item(c, &mapping, &arg)?;
        indices = intersection(c, indices, candidates)?;
    }
    Ok(indices)
}
