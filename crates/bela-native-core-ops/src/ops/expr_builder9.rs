//! Shared-table operations of `sympy.core.expr` and related.
//!
//! Scaffolded by `just new-op`; registered by `register_ops!` below.

#![allow(clippy::unnecessary_wraps)]

use crate::bind::Args;
use crate::context::Ctx;
use crate::error::Result;
use crate::object::class::ClassSpec;
use crate::object::{attr, instance, iter, list, slot};
use crate::op::{Lit, Op, Ty, opt, pos};
use crate::value::Value;
use bela_core::Error;

/// `__init__(self, op, args=None, validator=None, check=True)`
pub static EXPRBUILDER_INIT: Op = Op::method(
    "ExprBuilder.__init__",
    "sympy.core.expr.ExprBuilder.__init__",
    "ExprBuilder",
    &[
        pos("self", Ty::Any),
        pos("op", Ty::Any),
        opt("args", Ty::Any, Lit::None),
        opt("validator", Ty::Any, Lit::None),
        opt("check", Ty::Any, Lit::Bool(true)),
    ],
    Ty::Any,
    exprbuilder_init,
)
.borrow_objects();

fn exprbuilder_init(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let this = a.value(0);
    let op = a.value(1);
    if !attr::has(c, &op, "__call__")? {
        return Err(Error::Type(format!(
            "op {} needs to be callable",
            c.host.format_object(&op)?
        ))
        .into());
    }
    attr::set(c, &this, "op", op)?;
    let args = a.value(2);
    let args = if c.host.same_object(&args, &Value::None) {
        Value::Shared(list::new(vec![]).object())
    } else {
        args
    };
    attr::set(c, &this, "args", args)?;
    attr::set(c, &this, "validator", a.value(3))?;
    if !c.host.same_object(&a.value(3), &Value::None) && c.truthy(&a.value(4))? {
        attr::call(c, &this, "validate", vec![])?;
    }
    Ok(Value::None)
}

/// `_build_args(args)`
pub static EXPRBUILDER_BUILD_ARGS: Op = Op::method(
    "ExprBuilder._build_args",
    "sympy.core.expr.ExprBuilder._build_args",
    "ExprBuilder",
    &[pos("args", Ty::Any)],
    Ty::Any,
    exprbuilder_build_args,
)
.staticmethod()
.borrow_objects();

fn exprbuilder_build_args(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let mut args = vec![];
    let it = iter::of(c, &a.value(0))?;
    while let Some(item) = c.host.next_object(&it)? {
        args.push(if is_builder(c, &item)? {
            attr::call(c, &item, "build", vec![])?
        } else {
            item
        });
    }
    Ok(Value::Shared(list::new(args).object()))
}

/// `__getitem__(self, item)`
pub static EXPRBUILDER_GETITEM: Op = Op::method(
    "ExprBuilder.__getitem__",
    "sympy.core.expr.ExprBuilder.__getitem__",
    "ExprBuilder",
    &[pos("self", Ty::Any), pos("item", Ty::Any)],
    Ty::Any,
    exprbuilder_getitem,
)
.borrow_objects();

fn exprbuilder_getitem(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    if crate::object::compare::equal(c, &a.value(1), &Value::int(0))? {
        attr::get(c, &a.value(0), "op")
    } else {
        let args = attr::get(c, &a.value(0), "args")?;
        let index = crate::ops::polys::elements::operators::binary(
            c,
            crate::ops::polys::elements::operators::Arith::Sub,
            &a.value(1),
            &Value::int(1),
        )?;
        slot::get_item(c, &args, &index)
    }
}

/// `__repr__(self)`
pub static EXPRBUILDER_REPR: Op = Op::method(
    "ExprBuilder.__repr__",
    "sympy.core.expr.ExprBuilder.__repr__",
    "ExprBuilder",
    &[pos("self", Ty::Any)],
    Ty::Any,
    exprbuilder_repr,
)
.borrow_objects();

fn exprbuilder_repr(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let result = attr::call(c, &a.value(0), "build", vec![])?;
    Ok(Value::str(&c.host.format_object(&result)?))
}

/// `append_argument(self, arg, check=True)`
pub static EXPRBUILDER_APPEND_ARGUMENT: Op = Op::method(
    "ExprBuilder.append_argument",
    "sympy.core.expr.ExprBuilder.append_argument",
    "ExprBuilder",
    &[
        pos("self", Ty::Any),
        pos("arg", Ty::Any),
        opt("check", Ty::Any, Lit::Bool(true)),
    ],
    Ty::Any,
    exprbuilder_append_argument,
)
.borrow_objects();

fn exprbuilder_append_argument(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let this = a.value(0);
    attr::call(c, &attr::get(c, &this, "args")?, "append", vec![a.value(1)])?;
    if c.truthy(&attr::get(c, &this, "validator")?)? && c.truthy(&a.value(2))? {
        // Preserve the already-adopted complete #30132 original.
        attr::call(c, &this, "validate", vec![])?;
    }
    Ok(Value::None)
}

/// `build(self, check=True)`
pub static EXPRBUILDER_BUILD: Op = Op::method(
    "ExprBuilder.build",
    "sympy.core.expr.ExprBuilder.build",
    "ExprBuilder",
    &[pos("self", Ty::Any), opt("check", Ty::Any, Lit::Bool(true))],
    Ty::Any,
    exprbuilder_build,
)
.borrow_objects();

fn exprbuilder_build(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let this = a.value(0);
    let args = attr::call_lazy(c, &this, "_build_args", || {
        Ok(vec![attr::get(c, &this, "args")?])
    })?;
    if c.truthy(&attr::get(c, &this, "validator")?)? && c.truthy(&a.value(1))? {
        let validator = attr::get(c, &this, "validator")?;
        c.host.call_object(&validator, arguments(c, &args)?)?;
    }
    let op = attr::get(c, &this, "op")?;
    c.host.call_object(&op, arguments(c, &args)?)
}

/// `search_element(self, elem)`
pub static EXPRBUILDER_SEARCH_ELEMENT: Op = Op::method(
    "ExprBuilder.search_element",
    "sympy.core.expr.ExprBuilder.search_element",
    "ExprBuilder",
    &[pos("self", Ty::Any), pos("elem", Ty::Any)],
    Ty::Any,
    exprbuilder_search_element,
)
.borrow_objects();

fn exprbuilder_search_element(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let it = iter::of(c, &attr::get(c, &a.value(0), "args")?)?;
    let mut i = 0;
    while let Some(arg) = c.host.next_object(&it)? {
        if is_builder(c, &arg)? {
            let result = attr::call(c, &arg, "search_element", vec![a.value(1)])?;
            if !c.host.same_object(&result, &Value::None) {
                let head = Value::Tuple(vec![Value::int(i)]);
                if let Some(result) = c.host.binary_object("+", &head, &result)? {
                    return Ok(result);
                }
                if let Value::Tuple(tail) = result {
                    return Ok(Value::Tuple(
                        std::iter::once(Value::int(i)).chain(tail).collect(),
                    ));
                }
                return Err(Error::Type(format!(
                    "can only concatenate tuple (not \"{}\") to tuple",
                    c.host.type_name(&result)
                ))
                .into());
            }
        } else if c.host.same_object(&arg, &a.value(1)) {
            return Ok(Value::Tuple(vec![Value::int(i)]));
        }
        i += 1;
    }
    Ok(Value::None)
}

/// `validate(self)`
pub static EXPRBUILDER_VALIDATE: Op = Op::method(
    "ExprBuilder.validate",
    "sympy.core.expr.ExprBuilder.validate",
    "ExprBuilder",
    &[pos("self", Ty::Any)],
    Ty::Any,
    exprbuilder_validate,
)
.borrow_objects();

fn exprbuilder_validate(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let this = a.value(0);
    if c.host
        .same_object(&attr::get(c, &this, "validator")?, &Value::None)
    {
        return Ok(Value::None);
    }
    let args = attr::call_lazy(c, &this, "_build_args", || {
        Ok(vec![attr::get(c, &this, "args")?])
    })?;
    let validator = attr::get(c, &this, "validator")?;
    c.host.call_object(&validator, arguments(c, &args)?)?;
    Ok(Value::None)
}

crate::register_ops! {
    EXPRBUILDER_INIT,
    EXPRBUILDER_BUILD_ARGS,
    EXPRBUILDER_GETITEM,
    EXPRBUILDER_REPR,
    EXPRBUILDER_APPEND_ARGUMENT,
    EXPRBUILDER_BUILD,
    EXPRBUILDER_SEARCH_ELEMENT,
    EXPRBUILDER_VALIDATE,
}

fn arguments(c: &Ctx<'_>, value: &Value) -> Result<Vec<Value>> {
    let it = iter::of(c, value)?;
    let mut result = vec![];
    while let Some(arg) = c.host.next_object(&it)? {
        result.push(arg);
    }
    Ok(result)
}
fn is_builder(c: &Ctx<'_>, value: &Value) -> Result<bool> {
    if let Some(state) = instance::of(value) {
        if instance::view(&state)?.is_none() {
            return crate::class_identity::Identity::is_subclass(
                &instance::class(&state)?,
                &CLASS.identity(),
            );
        }
    }
    c.host
        .instance_of(value, &Value::Class("sympy.core.expr.ExprBuilder".into()))
}
pub static CLASS: ClassSpec = ClassSpec {
    key: "sympy.core.expr.ExprBuilder",
    name: "ExprBuilder",
    module: "sympy.core.expr",
    properties: &[],
    methods: &[
        &EXPRBUILDER_INIT,
        &EXPRBUILDER_BUILD_ARGS,
        &EXPRBUILDER_GETITEM,
        &EXPRBUILDER_REPR,
        &EXPRBUILDER_APPEND_ARGUMENT,
        &EXPRBUILDER_BUILD,
        &EXPRBUILDER_SEARCH_ELEMENT,
        &EXPRBUILDER_VALIDATE,
    ],
};
