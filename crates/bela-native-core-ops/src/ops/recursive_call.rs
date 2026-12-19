//! Recursive application with live callability, args, child methods and func.

use crate::object::{attr, iter, slot};
use crate::op::{Op, Ty, pos, varargs};
use crate::{Args, Ctx, Result, Value};

pub static BASIC_RCALL: Op = Op::method(
    "Basic.rcall",
    "sympy.core.basic.Basic.rcall",
    "Basic",
    &[pos("self", Ty::Any), varargs("args", Ty::Any)],
    Ty::Any,
    recursive_call,
)
.borrow_objects();

/// PRIVATE_FUNCTIONS: distinguish source callability from the adapter Base's
/// convenience call slot; retain genuine caller-defined __call__ methods.
fn callable(c: &Ctx<'_>, value: &Value) -> Result<bool> {
    if !c.host.exports_containers() {
        return Ok(c.host.is_callable(value)
            || (!matches!(value, Value::Expr(_)) && attr::has(c, value, "__call__")?));
    }
    if !c.host.is_callable(value) {
        return Ok(false);
    }
    let basic = c
        .host
        .module_value("sympy.core.basic", "Basic", Value::Class("Basic".into()))?;
    let base = c
        .host
        .module_value("sympy_bela._sympy_bela", "Base", Value::Class("Basic".into()))?;
    let class = attr::get(c, value, "__class__")?;
    let mro = attr::get(c, &class, "__mro__")?;
    for owner in iter::items(c, &mro)? {
        let namespace = attr::get(c, &owner, "__dict__")?;
        if slot::contains(c, &namespace, &Value::str("__call__"))? {
            return Ok(!c.host.same_object(&owner, &basic) && !c.host.same_object(&owner, &base));
        }
    }
    Ok(false)
}

fn recursive_call(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    c.host.check_runtime_signals()?;
    let value = a.value(0);
    if callable(c, &value)? {
        let wrong_arity = if let Value::Expr(expr) = &value {
            bela_core::lambda::is_lambda(expr)
                && c.core.lambda_parts(expr)?.0.args().len() != a.varargs.len()
        } else {
            false
        };
        let result = if !c.host.exports_containers() {
            // Native recursive calls must keep the caller's engine context.
            if let Some(result) = crate::object::callable::call(c, &value, &a.varargs, &[]) {
                result
            } else if let Some(spec) = crate::context::native_node_class(&value)
                && let Some(op) = crate::object::class::find_method(spec, "__call__")
            {
                let args = std::iter::once(value)
                    .chain(a.varargs.iter().cloned())
                    .collect();
                c.host.call_operation(c, op, args)
            } else {
                c.call_value(&value, a.varargs.clone())
            }
        } else {
            c.host.call_object(&value, a.varargs.clone())
        };
        return result.map_err(|error| match error {
            crate::NativeError::Core(bela_core::Error::Type(message)) if wrong_arity => {
                bela_core::Error::BadArguments(message).into()
            }
            error => error,
        });
    }
    let arguments = attr::get(c, &value, "args")?;
    if !c.truthy(&arguments)? {
        return Ok(value);
    }
    // Source reads self.args again after its truth test, before child calls.
    let arguments = attr::get(c, &value, "args")?;
    let mut children = Vec::new();
    for argument in iter::items(c, &arguments)? {
        children.push(if c.host.exports_containers() {
            attr::call(c, &argument, "rcall", a.varargs.clone())?
        } else {
            let args = std::iter::once(argument)
                .chain(a.varargs.iter().cloned())
                .collect();
            c.host.call_operation(c, &BASIC_RCALL, args)?
        });
    }
    if c.host.exports_containers() {
        let constructor = attr::get(c, &value, "func")?;
        c.host.call_object(&constructor, children)
    } else {
        c.host.rebuild(c.core, &value, children)
    }
}

crate::register_ops! { BASIC_RCALL, }
