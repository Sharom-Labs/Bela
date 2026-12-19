//! Shared-table operations of `sympy.polys.compatibility` and related.
//!
//! Scaffolded by `just new-op`; registered by `register_ops!` below.

#![allow(clippy::unnecessary_wraps)]

use crate::bind::Args;
use crate::context::Ctx;
use crate::error::Result;
use crate::object::class::{ClassSpec, Layout, Shape};
use crate::op::{Lit, Op, Ty, opt, pos};
use crate::value::Value;
#[allow(unused_imports)]
use crate::{CtxPolysExt as _, HostPolysExt as _, ValueExt as _};

/// `drop(self, gen)`
pub static IPOLYS_DROP: Op = Op::method(
    "IPolys.drop",
    "sympy.polys.compatibility.IPolys.drop",
    "IPolys",
    &[pos("self", Ty::Any), pos("gen", Ty::Any)],
    Ty::Any,
    ipolys_drop,
)
.borrow_objects();

fn ipolys_drop(_c: &Ctx<'_>, _a: &Args) -> Result<Value> {
    Ok(Value::None)
}

/// `clone(self, symbols=None, domain=None, order=None)`
pub static IPOLYS_CLONE: Op = Op::method(
    "IPolys.clone",
    "sympy.polys.compatibility.IPolys.clone",
    "IPolys",
    &[
        pos("self", Ty::Any),
        opt("symbols", Ty::Any, Lit::None),
        opt("domain", Ty::Any, Lit::None),
        opt("order", Ty::Any, Lit::None),
    ],
    Ty::Any,
    ipolys_clone,
)
.borrow_objects();

fn ipolys_clone(_c: &Ctx<'_>, _a: &Args) -> Result<Value> {
    Ok(Value::None)
}

/// `to_ground(self)`
pub static IPOLYS_TO_GROUND: Op = Op::method(
    "IPolys.to_ground",
    "sympy.polys.compatibility.IPolys.to_ground",
    "IPolys",
    &[pos("self", Ty::Any)],
    Ty::Any,
    ipolys_to_ground,
)
.borrow_objects();

fn ipolys_to_ground(_c: &Ctx<'_>, _a: &Args) -> Result<Value> {
    Ok(Value::None)
}

/// `ground_new(self, element)`
pub static IPOLYS_GROUND_NEW: Op = Op::method(
    "IPolys.ground_new",
    "sympy.polys.compatibility.IPolys.ground_new",
    "IPolys",
    &[pos("self", Ty::Any), pos("element", Ty::Any)],
    Ty::Any,
    ipolys_ground_new,
)
.borrow_objects();

fn ipolys_ground_new(_c: &Ctx<'_>, _a: &Args) -> Result<Value> {
    Ok(Value::None)
}

/// `domain_new(self, element)`
pub static IPOLYS_DOMAIN_NEW: Op = Op::method(
    "IPolys.domain_new",
    "sympy.polys.compatibility.IPolys.domain_new",
    "IPolys",
    &[pos("self", Ty::Any), pos("element", Ty::Any)],
    Ty::Any,
    ipolys_domain_new,
)
.borrow_objects();

fn ipolys_domain_new(_c: &Ctx<'_>, _a: &Args) -> Result<Value> {
    Ok(Value::None)
}

/// `from_dict(self, d)`
pub static IPOLYS_FROM_DICT: Op = Op::method(
    "IPolys.from_dict",
    "sympy.polys.compatibility.IPolys.from_dict",
    "IPolys",
    &[pos("self", Ty::Any), pos("d", Ty::Any)],
    Ty::Any,
    ipolys_from_dict,
)
.borrow_objects();

fn ipolys_from_dict(_c: &Ctx<'_>, _a: &Args) -> Result<Value> {
    Ok(Value::None)
}

crate::register_ops! {
    IPOLYS_DROP,
    IPOLYS_CLONE,
    IPOLYS_TO_GROUND,
    IPOLYS_GROUND_NEW,
    IPOLYS_DOMAIN_NEW,
    IPOLYS_FROM_DICT,
}

// Source's mixin extension points have no state and deliberately return None.
pub static CLASS: ClassSpec = ClassSpec {
    key: "sympy.polys.compatibility.IPolys",
    name: "IPolys",
    module: "sympy.polys.compatibility",
    properties: &[],
    methods: &[
        &IPOLYS_DROP,
        &IPOLYS_CLONE,
        &IPOLYS_TO_GROUND,
        &IPOLYS_GROUND_NEW,
        &IPOLYS_DOMAIN_NEW,
        &IPOLYS_FROM_DICT,
    ],
};
static SHAPE: Shape = Shape {
    class: &CLASS,
    layout: Layout::Dict,
    mro: &[],
};
crate::register_classes! { CLASS, }
crate::register_shapes! { SHAPE, }
