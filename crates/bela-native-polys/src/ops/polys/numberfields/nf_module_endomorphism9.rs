//! Shared-table operations of `sympy.polys.numberfields.modules` and related.
//!
//! Scaffolded by `just new-op`; registered by `register_ops!` below.

#![allow(clippy::unnecessary_wraps)]

use super::nf_morphism_support9::MODULE;
use crate::bind::Args;
use crate::context::Ctx;
use crate::error::Result;
use crate::object::base;
use crate::object::class::{ClassSpec, Layout, Shape};
use crate::op::{Op, Ty, pos};
use crate::value::Value;
#[allow(unused_imports)]
use crate::{CtxPolysExt as _, HostPolysExt as _, ValueExt as _};

/// `__init__(self, domain, mapping)`
pub static MODULEENDOMORPHISM_INIT: Op = Op::method(
    "ModuleEndomorphism.__init__",
    "sympy.polys.numberfields.modules.ModuleEndomorphism.__init__",
    "ModuleEndomorphism",
    &[
        pos("self", Ty::Any),
        pos("domain", Ty::Any),
        pos("mapping", Ty::Any),
    ],
    Ty::Any,
    moduleendomorphism_init,
)
.borrow_objects();

fn moduleendomorphism_init(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let this = a.value(0);
    base::call_super(
        c,
        &this,
        base::Base::Native(&CLASS),
        "__init__",
        vec![a.value(1), a.value(1), a.value(2)],
        vec![],
    )?;
    Ok(Value::None)
}

crate::register_ops! {
    MODULEENDOMORPHISM_INIT,
}

pub static CLASS: ClassSpec = ClassSpec {
    key: "sympy.polys.numberfields.modules.ModuleEndomorphism",
    name: "ModuleEndomorphism",
    module: MODULE,
    properties: &[],
    methods: &[&MODULEENDOMORPHISM_INIT],
};
static SHAPE: Shape = Shape {
    class: &CLASS,
    layout: Layout::Dict,
    mro: &[&super::nf_homomorphisms9::CLASS],
};
crate::register_classes! {CLASS,}
crate::register_shapes! {SHAPE,}
