//! Shared-table operations of `sympy.utilities.lambdify` and related.
//!
//! Scaffolded by `just new-op`; registered by `register_ops!` below.

#![allow(clippy::unnecessary_wraps)]

use crate::bind::Args;
use crate::context::Ctx;
use crate::error::Result;
use crate::op::{Lit, Op, Ty, opt, pos};
use crate::value::Value;
use bela_core::Error;

#[path = "lambdastr30_impl.rs"]
pub mod implementation;
pub use implementation::PRINT_LOCAL;

/// `lambdastr(args, expr, printer=None, dummify=None)`
pub static LAMBDASTR: Op = Op::function(
    "lambdastr",
    "sympy.utilities.lambdify.lambdastr",
    &[
        pos("args", Ty::Any),
        pos("expr", Ty::Any),
        opt("printer", Ty::Any, Lit::None),
        opt("dummify", Ty::Any, Lit::None),
    ],
    Ty::Any,
    lambdastr,
)
.borrow_objects();

pub fn lambdastr(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    implementation::run(c, a)
}

crate::register_ops! {
    LAMBDASTR,
    RECURSIVE_TO_STRING,
    PRINT_LOCAL,
}

/// `_recursive_to_string(doprint, arg)`
pub static RECURSIVE_TO_STRING: Op = Op::function(
    "_recursive_to_string",
    "sympy.utilities.lambdify._recursive_to_string",
    &[pos("doprint", Ty::Any), pos("arg", Ty::Any)],
    Ty::Any,
    recursive_to_string,
)
.borrow_objects();

pub fn recursive_to_string(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    implementation::recursive(c, &a.value(0), &a.value(1))
}
