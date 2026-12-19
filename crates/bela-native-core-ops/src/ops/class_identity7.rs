//! Class-identity metadata transport, not class-name mathematical dispatch.
use crate::class_identity::Identity;
use crate::{
    Op, Value,
    op::{Ty, pos, varargs, varkw},
};

pub static RETAIN: Op = Op::function(
    "_class_identity",
    "sympy_bela._runtime.class_identity",
    &[pos("cls", Ty::Any)],
    Ty::Any,
    |c, a| Ok(Value::ClassIdentity(c.host.class_identity(&a.value(0))?)),
);
pub static INFO: Op = Op::function(
    "_class_identity_info",
    "sympy_bela._runtime.class_identity_info",
    &[pos("cls", Ty::Any)],
    Ty::Any,
    |c, a| {
        let class = c.host.class_identity(&a.value(0))?;
        let info = class.info()?;
        Ok(Value::Tuple(vec![
            Value::Str(info.name),
            Value::Str(info.module),
            Value::Str(info.qualname),
            Value::int_u64(class.id()),
        ]))
    },
);
pub static BASES: Op = Op::function(
    "_class_identity_bases",
    "sympy_bela._runtime.class_identity_bases",
    &[pos("cls", Ty::Any)],
    Ty::Any,
    |c, a| {
        Ok(Value::Tuple(
            c.host
                .class_identity(&a.value(0))?
                .bases()?
                .into_iter()
                .map(Value::ClassIdentity)
                .collect(),
        ))
    },
);
pub static SAME: Op = Op::function(
    "_class_identity_same",
    "sympy_bela._runtime.class_identity_same",
    &[pos("left", Ty::Any), pos("right", Ty::Any)],
    Ty::Any,
    |c, a| {
        Ok(Value::Bool(Identity::same(
            &c.host.class_identity(&a.value(0))?,
            &c.host.class_identity(&a.value(1))?,
        )))
    },
);
pub static SUBCLASS: Op = Op::function(
    "_class_identity_subclass",
    "sympy_bela._runtime.class_identity_subclass",
    &[pos("cls", Ty::Any), pos("base", Ty::Any)],
    Ty::Any,
    |c, a| {
        Ok(Value::Bool(Identity::is_subclass(
            &c.host.class_identity(&a.value(0))?,
            &c.host.class_identity(&a.value(1))?,
        )?))
    },
);

/// Internal call protocol probe, not a claimed public mathematical operation.
/// Engine predicates use their native body; retained types honor their explicit
/// constructor policy. Only genuine caller values use the adapter callback.
pub static INVOKE: Op = Op::function(
    "_native_invoke",
    "sympy_bela._runtime.invoke",
    &[
        pos("function", Ty::Any),
        varargs("args", Ty::Any),
        varkw("kwargs"),
    ],
    Ty::Any,
    |c, a| {
        let mut function = a.value(0);
        // A function class named by a C caller (`sin`) is that class (G20).
        if let Value::Class(name) = &function
            && let Some(f) = crate::function_classes::known(name)
        {
            function = Value::Function(f);
        }
        // `Add`/`Mul` named by a C caller: core's constructor (G32).
        if let Some(result) =
            crate::object::construct::call_expression_class(c, &function, &a.varargs, &a.varkw)
        {
            return result;
        }
        if !matches!(function, Value::Function(_)) && c.host.is_type(&function) {
            function = Value::ClassIdentity(c.host.class_identity(&function)?);
        }
        if let Some(result) = crate::context::call_predicate(c, &function, &a.varargs, &a.varkw) {
            return result;
        }
        if a.varkw.is_empty() {
            c.host.call(&function, a.varargs.clone())
        } else {
            c.host
                .call_kw(&function, a.varargs.clone(), a.varkw.clone())
        }
    },
);
