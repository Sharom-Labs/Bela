//! Shared-table operations of `sympy.polys.domains.domainelement` and related.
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
use bela_core::Error;

/// `parent(self)`
pub static DOMAINELEMENT_PARENT: Op = Op::method(
    "DomainElement.parent",
    "sympy.polys.domains.domainelement.DomainElement.parent",
    "DomainElement",
    &[pos("self", Ty::Any)],
    Ty::Any,
    domainelement_parent,
)
.borrow_objects();

fn domainelement_parent(_c: &Ctx<'_>, _a: &Args) -> Result<Value> {
    Err(Error::NotImplemented("abstract method".into()).into())
}

crate::register_ops! {
    DOMAINELEMENT_PARENT,
}

use crate::object::class::{ClassSpec, Layout, Shape};
pub static CLASS: ClassSpec = ClassSpec {
    key: "sympy.polys.domains.domainelement.DomainElement",
    name: "DomainElement",
    module: "sympy.polys.domains.domainelement",
    properties: &[],
    methods: &[&DOMAINELEMENT_PARENT],
};
static SHAPE: Shape = Shape {
    class: &CLASS,
    layout: Layout::Slots {
        names: &[],
        dict: false,
    },
    mro: &[],
};
crate::register_classes! { CLASS, }
crate::register_shapes! { SHAPE, }
