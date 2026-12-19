//! `sympy.functions`: the function classes' own methods (`sin.eval`,
//! `sin.fdiff`, `sin.taylor_term`, `sin.inverse`, `sin.as_real_imag`,
//! `sin.period`).
//!
//! SymPy declares these once per class, so the table has one descriptor
//! per class and method, each with SymPy's own parameter names; a macro
//! per method shape instantiates them over the classes, and the kernels
//! are the engine's evaluation, derivative and series code.

use bela_core::Func;

use crate::context::Ctx;
use crate::value::Value;

pub mod eval;
pub mod fdiff;
pub mod inverse;
pub mod members;
pub mod motzkin;
pub mod parts;
pub mod taylor_term;

/// The built-in function a class argument stands for: the class C names
/// (`"sin"`), the host's own class object, or `own` (the class the
/// operation is declared on) for a subclass, which inherits the method.
pub fn class_func(ctx: &Ctx<'_>, cls: &Value, own: &str) -> Option<Func> {
    let named = match cls {
        Value::Class(n) | Value::Str(n) => Func::from_name(n),
        v => ctx.host.builtin_function(v),
    };
    named.or_else(|| Func::from_name(own))
}
