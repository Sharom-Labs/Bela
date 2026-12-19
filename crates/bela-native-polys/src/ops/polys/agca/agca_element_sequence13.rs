//! Shared-table operations of `sympy.polys.agca.modules` and related.
//!
//! Scaffolded by `just new-op`; registered by `register_ops!` below.

#![allow(clippy::unnecessary_wraps)]

use crate::bind::Args;
use crate::context::Ctx;
use crate::error::Result;
use crate::object::{attr, iter, slot};
use crate::op::{Op, Ty, pos};
use crate::value::Value;
#[allow(unused_imports)]
use crate::{CtxPolysExt as _, HostPolysExt as _, ValueExt as _};

/// `__iter__(self)`
pub static FREEMODULEELEMENT_DUNDER_ITER: Op = Op::method(
    "FreeModuleElement.__iter__",
    "sympy.polys.agca.modules.FreeModuleElement.__iter__",
    "FreeModuleElement",
    &[pos("self", Ty::Any)],
    Ty::Any,
    freemoduleelement_dunder_iter,
)
.borrow_objects();

fn freemoduleelement_dunder_iter(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    iter::of(c, &attr::get(c, &a.value(0), "data")?)
}

/// `__getitem__(self, idx)`
pub static FREEMODULEELEMENT_DUNDER_GETITEM: Op = Op::method(
    "FreeModuleElement.__getitem__",
    "sympy.polys.agca.modules.FreeModuleElement.__getitem__",
    "FreeModuleElement",
    &[pos("self", Ty::Any), pos("idx", Ty::Any)],
    Ty::Any,
    freemoduleelement_dunder_getitem,
)
.borrow_objects();

fn freemoduleelement_dunder_getitem(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    slot::get_item(c, &attr::get(c, &a.value(0), "data")?, &a.value(1))
}

crate::register_ops! {
    FREEMODULEELEMENT_DUNDER_ITER,
    FREEMODULEELEMENT_DUNDER_GETITEM,
}
