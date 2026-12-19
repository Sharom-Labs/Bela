//! Options cloning through ordinary dictionary-subclass protocols.
//! Scaffolded with just new-op --class sympy.polys.polyoptions.Options.
use crate::object::{attr, base, iter, slot};
use crate::op::{Lit, Op, Ty, opt, pos};
use crate::{Args, Ctx, Result, Value};
use bela_core::Error;

pub static OPTIONS_CLONE: Op = Op::method(
    "Options.clone",
    "sympy.polys.polyoptions.Options.clone",
    "Options",
    &[
        pos("self", Ty::Any),
        opt("updates", Ty::Any, Lit::SharedDict("Options.clone.updates")),
    ],
    Ty::Any,
    clone,
)
.borrow_objects();
fn clone(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let dictionary =
        base::global_value(c, "sympy.polys.polyoptions", "dict", Value::Builtin("dict"))?;
    let allocator = if matches!(dictionary, Value::Builtin("dict")) {
        None
    } else {
        Some(attr::get(c, &dictionary, "__new__")?)
    };
    let class = attr::get(c, &a.value(0), "__class__")?;
    let result = match allocator {
        Some(allocator) => base::construct(c, &allocator, vec![class], vec![])?,
        None => base::call_on_class(
            c,
            base::Base::Named("builtins", "dict"),
            "__new__",
            vec![class],
            vec![],
        )?,
    };
    for owner in [a.value(0), a.value(1)] {
        let items = attr::call(c, &owner, "items", vec![])?;
        let iterator = iter::of(c, &items)?;
        while let Some(pair) = c.host.next_object(&iterator)? {
            let (key, value) = unpack(c, &pair)?;
            slot::set_item(c, &result, key, value)?;
        }
    }
    Ok(result)
}
fn unpack(c: &Ctx<'_>, value: &Value) -> Result<(Value, Value)> {
    if let Some(mut values) = c.host.exact_unpack_items(value)? {
        if values.len() != 2 {
            return Err(Error::Unpack {
                expected: 2,
                got: values.len(),
            }
            .into());
        }
        let second = values.pop().unwrap();
        return Ok((values.pop().unwrap(), second));
    }
    let iterator = c.host.unpack_iterator(value)?;
    let mut values = Vec::new();
    for _ in 0..2 {
        let Some(value) = c.host.next_object(&iterator)? else {
            return Err(Error::Unpack {
                expected: 2,
                got: values.len(),
            }
            .into());
        };
        values.push(value);
    }
    if c.host.next_object(&iterator)?.is_some() {
        return Err(Error::InvalidArgument("too many values to unpack (expected 2)".into()).into());
    }
    let second = values.pop().unwrap();
    Ok((values.pop().unwrap(), second))
}
crate::register_ops! { OPTIONS_CLONE, }
