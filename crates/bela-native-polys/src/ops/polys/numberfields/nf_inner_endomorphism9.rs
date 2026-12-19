//! Shared-table operations of `sympy.polys.numberfields.modules` and related.
//!
//! Scaffolded by `just new-op`; registered by `register_ops!` below.

#![allow(clippy::unnecessary_wraps)]

use super::nf_morphism_support9::{MODULE, set};
use crate::bind::Args;
use crate::context::Ctx;
use crate::error::Result;
use crate::object::class::{ClassSpec, Layout, Shape};
use crate::object::{base, slot};
use crate::op::{Op, Ty, pos};
use crate::value::Value;
#[allow(unused_imports)]
use crate::{CtxPolysExt as _, HostPolysExt as _, ValueExt as _};

/// `__init__(self, domain, multiplier)`
pub static INNERENDOMORPHISM_INIT: Op = Op::method(
    "InnerEndomorphism.__init__",
    "sympy.polys.numberfields.modules.InnerEndomorphism.__init__",
    "InnerEndomorphism",
    &[
        pos("self", Ty::Any),
        pos("domain", Ty::Any),
        pos("multiplier", Ty::Any),
    ],
    Ty::Any,
    innerendomorphism_init,
)
.borrow_objects();

fn innerendomorphism_init(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let this = a.value(0);
    let mapping = crate::object::callable::function(crate::object::callable::Function {
        op: &MAPPING,
        captures: Value::Shared(crate::object::list::new(vec![a.value(2)]).object()),
        capture_names: &["multiplier"],
        defaults: vec![],
        name: "<lambda>",
        qualname: "InnerEndomorphism.__init__.<locals>.<lambda>",
        module: MODULE,
    });
    base::call_super(
        c,
        &this,
        base::Base::Native(&CLASS),
        "__init__",
        vec![a.value(1), mapping],
        vec![],
    )?;
    set(c, &this, "multiplier", a.value(2))?;
    Ok(Value::None)
}

crate::register_ops! {
    INNERENDOMORPHISM_INIT,
    MAPPING,
}

static MAPPING: Op = Op::function(
    "_nf_inner_mapping",
    "sympy_bela._runtime.nf_inner_mapping",
    &[pos("environment", Ty::Any), pos("x", Ty::Any)],
    Ty::Any,
    |c, a| {
        let multiplier = slot::get_item(c, &a.value(0), &Value::int(0))?;
        super::nf_module9::multiply(c, &multiplier, &a.value(1))
    },
)
.borrow_objects();

pub static CLASS: ClassSpec = ClassSpec {
    key: "sympy.polys.numberfields.modules.InnerEndomorphism",
    name: "InnerEndomorphism",
    module: MODULE,
    properties: &[],
    methods: &[&INNERENDOMORPHISM_INIT],
};
static SHAPE: Shape = Shape {
    class: &CLASS,
    layout: Layout::Dict,
    mro: &[
        &super::nf_module_endomorphism9::CLASS,
        &super::nf_homomorphisms9::CLASS,
    ],
};
crate::register_classes! {CLASS,}
crate::register_shapes! {SHAPE,}
