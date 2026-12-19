//! Source ground-type placeholders: constructors deliberately ignore their input.
use crate::bind::Args;
use crate::object::class::{ClassSpec, Layout, Shape};
use crate::op::{Op, Ty, pos};
use crate::{Ctx, Result, Value};
#[allow(unused_imports)]
use crate::{CtxPolysExt as _, HostPolysExt as _, ValueExt as _};

fn init(_c: &Ctx<'_>, _a: &Args) -> Result<Value> {
    Ok(Value::None)
}

pub static INTEGER_INIT: Op = Op::method(
    "_GMPYInteger.__init__",
    "sympy.polys.domains.groundtypes._GMPYInteger.__init__",
    "_GMPYInteger",
    &[pos("self", Ty::Any), pos("obj", Ty::Any)],
    Ty::Any,
    init,
)
.borrow_objects();
pub static RATIONAL_INIT: Op = Op::method(
    "_GMPYRational.__init__",
    "sympy.polys.domains.groundtypes._GMPYRational.__init__",
    "_GMPYRational",
    &[pos("self", Ty::Any), pos("obj", Ty::Any)],
    Ty::Any,
    init,
)
.borrow_objects();

pub static INTEGER: ClassSpec = ClassSpec {
    key: "sympy.polys.domains.groundtypes._GMPYInteger",
    name: "_GMPYInteger",
    module: "sympy.polys.domains.groundtypes",
    properties: &[],
    methods: &[&INTEGER_INIT],
};
pub static RATIONAL: ClassSpec = ClassSpec {
    key: "sympy.polys.domains.groundtypes._GMPYRational",
    name: "_GMPYRational",
    module: "sympy.polys.domains.groundtypes",
    properties: &[],
    methods: &[&RATIONAL_INIT],
};
static INTEGER_SHAPE: Shape = Shape {
    class: &INTEGER,
    layout: Layout::Dict,
    mro: &[],
};
static RATIONAL_SHAPE: Shape = Shape {
    class: &RATIONAL,
    layout: Layout::Dict,
    mro: &[],
};
crate::register_classes! { INTEGER, RATIONAL, }
crate::register_shapes! { INTEGER_SHAPE, RATIONAL_SHAPE, }
crate::register_ops! { INTEGER_INIT, RATIONAL_INIT, }
