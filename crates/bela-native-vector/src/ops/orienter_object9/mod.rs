//! Orienter's instance state through the general Basic-backed object model
//! (candidate, adopted as object-N's G24 proof: the inherited
//! `Basic.__new__` keeps raw arguments and rejects keywords natively and
//! in Python).
use crate::Ctx;
use crate::bind::Args;
use crate::object::{
    attr,
    class::{ClassSpec, Layout, NodeKind, Shape},
};
use crate::op::{Op, Ty, pos};

pub static ROTATION_MATRIX: Op = Op::method(
    "Orienter.rotation_matrix",
    "sympy.vector.orienters.Orienter.rotation_matrix",
    "Orienter",
    &[pos("self", Ty::Any)],
    Ty::Any,
    |c: &Ctx<'_>, a: &Args| attr::get(c, &a.value(0), "_parent_orient"),
)
.borrow_objects();
crate::register_ops! { ROTATION_MATRIX, }

pub static CLASS: ClassSpec = ClassSpec {
    key: "sympy.vector.orienters.Orienter",
    name: "Orienter",
    module: "sympy.vector.orienters",
    properties: &[],
    methods: &[&ROTATION_MATRIX],
};
static SHAPE: Shape = Shape {
    class: &CLASS,
    mro: &[],
    layout: Layout::BasicBacked,
};
static KIND: NodeKind = NodeKind {
    class: &CLASS,
    kind: bela_core::opaque::OpaqueKind::Basic,
};
crate::register_classes! { CLASS, }
crate::register_shapes! { SHAPE, }
crate::register_node_kinds! { KIND, }
