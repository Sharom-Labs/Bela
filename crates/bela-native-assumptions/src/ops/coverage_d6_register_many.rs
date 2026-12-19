//! Predicate.register_many: a native lexical decorator over live registration.
use crate::object::{attr, base, callable, dict, iter, list};
use crate::op::{Op, Ty, pos, varargs, varkw};
use crate::{Args, Ctx, Result, Value};
use bela_core::Error;

const MODULE: &str = "sympy.assumptions.assume";
const QUALNAME: &str = "Predicate.register_many.<locals>._";

pub static PREDICATE_REGISTER_MANY: Op = Op::method(
    "Predicate.register_many",
    "sympy.assumptions.assume.Predicate.register_many",
    "Predicate",
    &[
        pos("cls", Ty::Any),
        varargs("types", Ty::Any),
        varkw("kwargs"),
    ],
    Ty::Any,
    register_many,
)
.classmethod()
.borrow_objects();

crate::register_ops! { PREDICATE_REGISTER_MANY, APPLY, }

static APPLY: Op = Op::function(
    QUALNAME,
    "sympy_bela._runtime.Predicate.register_many.apply",
    &[pos("captures", Ty::Any), pos("func", Ty::Any)],
    Ty::Any,
    apply,
)
.borrow_objects();

fn register_many(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let kwargs = dict::new(dict::Flavor::Dict);
    for (name, value) in &a.varkw {
        dict::set_item(c, &kwargs, Value::str(name), value.clone())?;
    }
    Ok(callable::function(callable::Function {
        op: &APPLY,
        captures: Value::Tuple(vec![
            a.value(0),
            Value::Shared(kwargs.object()),
            Value::Tuple(a.varargs.clone()),
        ]),
        capture_names: &["cls", "kwargs", "types"],
        defaults: vec![],
        name: "_",
        qualname: QUALNAME,
        module: MODULE,
    }))
}

fn sequence(c: &Ctx<'_>, value: &Value) -> Result<bool> {
    if c.host.exports_containers() {
        let helper =
            c.host
                .module_namespace_value(MODULE, "is_sequence", Value::Builtin("is_sequence"))?;
        let result = base::construct(c, &helper, vec![value.clone()], vec![])?;
        return c.truthy(&result);
    }
    // Reuse the host's sequence protocol, including native mutable lists.
    Ok(c.host.is_sequence(value)? || list::of(value).is_some())
}

fn apply(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let captures = iter::items(c, &a.value(0))?;
    for signature in iter::items(c, &captures[2])? {
        let signature = if sequence(c, &signature)? {
            signature
        } else {
            Value::Tuple(vec![signature])
        };
        let register = attr::get(c, &captures[0], "register")?;
        let args = base::star_items(c, &register, &signature)?;
        let entries = if let Some(kwargs) = dict::of(&captures[1]) {
            dict::items(c, &kwargs)?
        } else {
            // Published lexical cells contain the runtime's live dictionary.
            // Reuse strict mapping unpack, including dict-subclass fast paths.
            let kwargs = dict::new(dict::Flavor::Dict);
            if !c
                .host
                .unpack_mapping_into(&Value::Shared(kwargs.object()), &captures[1])?
            {
                return Err(Error::Type("argument after ** must be a mapping".into()).into());
            }
            dict::items(c, &kwargs)?
        };
        let mut keywords = vec![];
        for (name, value) in entries {
            let name = match &name {
                Value::Str(name) => name.to_string(),
                _ => c
                    .host
                    .str_arg(&name)
                    .ok_or_else(|| Error::Type("keywords must be strings".into()))?,
            };
            keywords.push((name, value));
        }
        let decorator = base::construct(c, &register, args, keywords)?;
        base::construct(c, &decorator, vec![a.value(1)], vec![])?;
    }
    Ok(Value::None)
}
