//! The strategies functions that are plain computations (no rule
//! closure): `core.identity`, `branch.core.identity`, `util.assoc` and
//! `rl.unpack`.

use bela_core::Error;

use crate::context::readers::list;
use crate::error::NativeError;
use crate::op::{Op, Ty, pos};
use crate::value::Value;

pub static IDENTITY: Op = Op::function(
    "strategies.identity",
    "sympy.strategies.core.identity",
    &[pos("x", Ty::Any)],
    Ty::Any,
    |_, a| Ok(a.value(0)),
)
.borrow_objects()
.bind_policy(crate::op::BindPolicy {
    diagnostic_name: Some("identity"),
});

pub static BRANCH_IDENTITY: Op = Op::function(
    "branch.identity",
    "sympy.strategies.branch.core.identity",
    &[pos("x", Ty::Any)],
    Ty::Any,
    |_, a| {
        let mut item = Some(a.value(0));
        Ok(Value::iter(move || Ok(item.take())))
    },
)
.bind_policy(crate::op::BindPolicy {
    diagnostic_name: Some("identity"),
});

pub static ASSOC: Op = Op::function(
    "strategies.assoc",
    "sympy.strategies.util.assoc",
    &[pos("d", Ty::Any), pos("k", Ty::Any), pos("v", Ty::Any)],
    Ty::Any,
    super::unify::assoc,
)
.bind_policy(crate::op::BindPolicy {
    diagnostic_name: None,
});

pub static UNPACK: Op = Op::function(
    "rl.unpack",
    "sympy.strategies.rl.unpack",
    &[pos("expr", Ty::Any)],
    Ty::Any,
    |ctx, a| {
        let v = a.value(0);
        let args: Vec<Value> = match &v {
            Value::Expr(e) => e.args().iter().cloned().map(Value::Expr).collect(),
            Value::Foreign(_) => list(ctx, &ctx.host.get_attr(&v, "args")?)?,
            _ => {
                return Err(NativeError::Core(Error::Attribute(format!(
                    "'{}' object has no attribute 'args'",
                    ctx.host.type_name(&v)
                ))));
            }
        };
        match <[Value; 1]>::try_from(args) {
            Ok([only]) => Ok(only),
            Err(_) => Ok(v),
        }
    },
)
.bind_policy(crate::op::BindPolicy {
    diagnostic_name: None,
});
