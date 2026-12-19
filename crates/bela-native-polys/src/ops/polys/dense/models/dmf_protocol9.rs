//! Shared-table operations of `sympy.polys.polyclasses` and related.
//!
//! Scaffolded by `just new-op`; registered by `register_ops!` below.

#![allow(clippy::unnecessary_wraps)]

use crate::bind::Args;
use crate::context::Ctx;
use crate::error::Result;
use crate::op::{Op, Ty, pos};
use crate::value::Value;
#[allow(unused_imports)]
use crate::{CtxPolysExt as _, HostPolysExt as _, ValueExt as _};

/// `__neg__(f)`
pub static DMF_NEG: Op = Op::method(
    "DMF.__neg__",
    "sympy.polys.polyclasses.DMF.__neg__",
    "DMF",
    &[pos("f", Ty::Any)],
    Ty::Any,
    dmf_neg,
)
.borrow_objects();

fn dmf_neg(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    crate::object::attr::call(c, &a.value(0), "neg", vec![])
}

/// `__add__(f, g)`
pub static DMF_ADD: Op = Op::method(
    "DMF.__add__",
    "sympy.polys.polyclasses.DMF.__add__",
    "DMF",
    &[pos("f", Ty::Any), pos("g", Ty::Any)],
    Ty::Any,
    dmf_add,
)
.borrow_objects();

fn dmf_add(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    super::dmf_object9::operator(c, &a.value(0), &a.value(1), "add")
}

/// `__sub__(f, g)`
pub static DMF_SUB: Op = Op::method(
    "DMF.__sub__",
    "sympy.polys.polyclasses.DMF.__sub__",
    "DMF",
    &[pos("f", Ty::Any), pos("g", Ty::Any)],
    Ty::Any,
    dmf_sub,
)
.borrow_objects();

fn dmf_sub(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    super::dmf_object9::operator(c, &a.value(0), &a.value(1), "sub")
}

/// `__mul__(f, g)`
pub static DMF_MUL: Op = Op::method(
    "DMF.__mul__",
    "sympy.polys.polyclasses.DMF.__mul__",
    "DMF",
    &[pos("f", Ty::Any), pos("g", Ty::Any)],
    Ty::Any,
    dmf_mul,
)
.borrow_objects();

fn dmf_mul(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    super::dmf_object9::operator(c, &a.value(0), &a.value(1), "mul")
}

/// `__pow__(f, n)`
pub static DMF_POW: Op = Op::method(
    "DMF.__pow__",
    "sympy.polys.polyclasses.DMF.__pow__",
    "DMF",
    &[pos("f", Ty::Any), pos("n", Ty::Any)],
    Ty::Any,
    dmf_pow,
)
.borrow_objects();

fn dmf_pow(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    crate::object::attr::call(c, &a.value(0), "pow", vec![a.value(1)])
}

crate::register_ops! {
    DMF_NEG,
    DMF_ADD,
    DMF_SUB,
    DMF_MUL,
    DMF_POW,
}
