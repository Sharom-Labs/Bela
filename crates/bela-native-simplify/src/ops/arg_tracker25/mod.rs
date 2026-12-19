//! Shared-table operations of `sympy.simplify.cse_main` and related.
//!
//! Scaffolded by `just new-op`; registered by `register_ops!` below.

#![allow(clippy::unnecessary_wraps)]

use crate::bind::Args;
use crate::context::Ctx;
use crate::error::Result;
use crate::object::{attr, iter, slot};
use crate::op::{Op, Ty, pos};
use crate::value::Value;

/// `stop_arg_tracking(self, func_i)`
pub static FUNCARGTRACKER_STOP_ARG_TRACKING: Op = Op::method(
    "FuncArgTracker.stop_arg_tracking",
    "sympy.simplify.cse_main.FuncArgTracker.stop_arg_tracking",
    "FuncArgTracker",
    &[pos("self", Ty::Any), pos("func_i", Ty::Any)],
    Ty::Any,
    funcargtracker_stop_arg_tracking,
)
.borrow_objects();

pub fn funcargtracker_stop_arg_tracking(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let forward = attr::get(c, &a.value(0), "func_to_argset")?;
    let args = slot::get_item(c, &forward, &a.value(1))?;
    let iterator = iter::of(c, &args)?;
    while let Some(arg) = c.host.next_object(&iterator)? {
        let inverse = attr::get(c, &a.value(0), "arg_to_funcset")?;
        let functions = slot::get_item(c, &inverse, &arg)?;
        attr::call(c, &functions, "remove", vec![a.value(1)])?;
    }
    Ok(Value::None)
}

crate::register_ops! {
    FUNCARGTRACKER_STOP_ARG_TRACKING,
}
