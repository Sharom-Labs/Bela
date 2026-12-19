//! Shared-table operations of `sympy.polys.agca.ideals` and related.
//!
//! Scaffolded by `just new-op`; registered by `register_ops!` below.

#![allow(clippy::unnecessary_wraps)]

use crate::bind::Args;
use crate::context::Ctx;
use crate::error::Result;
use crate::object::class;
use crate::op::{Op, Ty, pos, varkw};
use crate::value::Value;
#[allow(unused_imports)]
use crate::{CtxPolysExt as _, HostPolysExt as _, ValueExt as _};

/// `__init__(self, ring, module)`
pub static MODULEIMPLEMENTEDIDEAL_DUNDER_INIT: Op = Op::method(
    "ModuleImplementedIdeal.__init__",
    "sympy.polys.agca.ideals.ModuleImplementedIdeal.__init__",
    "ModuleImplementedIdeal",
    &[
        pos("self", Ty::Any),
        pos("ring", Ty::Any),
        pos("module", Ty::Any),
    ],
    Ty::Any,
    moduleimplementedideal_dunder_init,
)
.borrow_objects();

fn moduleimplementedideal_dunder_init(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    super::agca_ideal_support13::implementation(c, a, "__init__")
}

/// `_contains_elem(self, x)`
pub static MODULEIMPLEMENTEDIDEAL_CONTAINS_ELEM: Op = Op::method(
    "ModuleImplementedIdeal._contains_elem",
    "sympy.polys.agca.ideals.ModuleImplementedIdeal._contains_elem",
    "ModuleImplementedIdeal",
    &[pos("self", Ty::Any), pos("x", Ty::Any)],
    Ty::Any,
    moduleimplementedideal_contains_elem,
)
.borrow_objects();

fn moduleimplementedideal_contains_elem(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    super::agca_ideal_support13::implementation(c, a, "_contains_elem")
}

/// `_contains_ideal(self, J)`
pub static MODULEIMPLEMENTEDIDEAL_CONTAINS_IDEAL: Op = Op::method(
    "ModuleImplementedIdeal._contains_ideal",
    "sympy.polys.agca.ideals.ModuleImplementedIdeal._contains_ideal",
    "ModuleImplementedIdeal",
    &[pos("self", Ty::Any), pos("J", Ty::Any)],
    Ty::Any,
    moduleimplementedideal_contains_ideal,
)
.borrow_objects();

fn moduleimplementedideal_contains_ideal(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    super::agca_ideal_support13::implementation(c, a, "_contains_ideal")
}

/// `_intersect(self, J)`
pub static MODULEIMPLEMENTEDIDEAL_INTERSECT: Op = Op::method(
    "ModuleImplementedIdeal._intersect",
    "sympy.polys.agca.ideals.ModuleImplementedIdeal._intersect",
    "ModuleImplementedIdeal",
    &[pos("self", Ty::Any), pos("J", Ty::Any)],
    Ty::Any,
    moduleimplementedideal_intersect,
)
.borrow_objects();

fn moduleimplementedideal_intersect(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    super::agca_ideal_support13::implementation(c, a, "_intersect")
}

/// `_quotient(self, J, **opts)`
pub static MODULEIMPLEMENTEDIDEAL_QUOTIENT: Op = Op::method(
    "ModuleImplementedIdeal._quotient",
    "sympy.polys.agca.ideals.ModuleImplementedIdeal._quotient",
    "ModuleImplementedIdeal",
    &[pos("self", Ty::Any), pos("J", Ty::Any), varkw("opts")],
    Ty::Any,
    moduleimplementedideal_quotient,
)
.borrow_objects();

fn moduleimplementedideal_quotient(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    super::agca_ideal_support13::implementation(c, a, "_quotient")
}

/// `_union(self, J)`
pub static MODULEIMPLEMENTEDIDEAL_UNION: Op = Op::method(
    "ModuleImplementedIdeal._union",
    "sympy.polys.agca.ideals.ModuleImplementedIdeal._union",
    "ModuleImplementedIdeal",
    &[pos("self", Ty::Any), pos("J", Ty::Any)],
    Ty::Any,
    moduleimplementedideal_union,
)
.borrow_objects();

fn moduleimplementedideal_union(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    super::agca_ideal_support13::implementation(c, a, "_union")
}

/// `is_zero(self)`
pub static MODULEIMPLEMENTEDIDEAL_IS_ZERO: Op = Op::method(
    "ModuleImplementedIdeal.is_zero",
    "sympy.polys.agca.ideals.ModuleImplementedIdeal.is_zero",
    "ModuleImplementedIdeal",
    &[pos("self", Ty::Any)],
    Ty::Any,
    moduleimplementedideal_is_zero,
)
.borrow_objects();

fn moduleimplementedideal_is_zero(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    super::agca_ideal_support13::implementation(c, a, "is_zero")
}

/// `is_whole_ring(self)`
pub static MODULEIMPLEMENTEDIDEAL_IS_WHOLE_RING: Op = Op::method(
    "ModuleImplementedIdeal.is_whole_ring",
    "sympy.polys.agca.ideals.ModuleImplementedIdeal.is_whole_ring",
    "ModuleImplementedIdeal",
    &[pos("self", Ty::Any)],
    Ty::Any,
    moduleimplementedideal_is_whole_ring,
)
.borrow_objects();

fn moduleimplementedideal_is_whole_ring(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    super::agca_ideal_support13::implementation(c, a, "is_whole_ring")
}

/// `__repr__(self)`
pub static MODULEIMPLEMENTEDIDEAL_DUNDER_REPR: Op = Op::method(
    "ModuleImplementedIdeal.__repr__",
    "sympy.polys.agca.ideals.ModuleImplementedIdeal.__repr__",
    "ModuleImplementedIdeal",
    &[pos("self", Ty::Any)],
    Ty::Any,
    moduleimplementedideal_dunder_repr,
)
.borrow_objects();

fn moduleimplementedideal_dunder_repr(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    super::agca_ideal_support13::implementation(c, a, "__repr__")
}

/// `_product(self, J)`
pub static MODULEIMPLEMENTEDIDEAL_PRODUCT: Op = Op::method(
    "ModuleImplementedIdeal._product",
    "sympy.polys.agca.ideals.ModuleImplementedIdeal._product",
    "ModuleImplementedIdeal",
    &[pos("self", Ty::Any), pos("J", Ty::Any)],
    Ty::Any,
    moduleimplementedideal_product,
)
.borrow_objects();

fn moduleimplementedideal_product(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    super::agca_ideal_support13::implementation(c, a, "_product")
}

/// `in_terms_of_generators(self, e)`
pub static MODULEIMPLEMENTEDIDEAL_IN_TERMS_OF_GENERATORS: Op = Op::method(
    "ModuleImplementedIdeal.in_terms_of_generators",
    "sympy.polys.agca.ideals.ModuleImplementedIdeal.in_terms_of_generators",
    "ModuleImplementedIdeal",
    &[pos("self", Ty::Any), pos("e", Ty::Any)],
    Ty::Any,
    moduleimplementedideal_in_terms_of_generators,
)
.borrow_objects();

fn moduleimplementedideal_in_terms_of_generators(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    super::agca_ideal_support13::implementation(c, a, "in_terms_of_generators")
}

/// `reduce_element(self, x, **options)`
pub static MODULEIMPLEMENTEDIDEAL_REDUCE_ELEMENT: Op = Op::method(
    "ModuleImplementedIdeal.reduce_element",
    "sympy.polys.agca.ideals.ModuleImplementedIdeal.reduce_element",
    "ModuleImplementedIdeal",
    &[pos("self", Ty::Any), pos("x", Ty::Any), varkw("options")],
    Ty::Any,
    moduleimplementedideal_reduce_element,
)
.borrow_objects();

fn moduleimplementedideal_reduce_element(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    super::agca_ideal_support13::implementation(c, a, "reduce_element")
}

crate::register_ops! {
    MODULEIMPLEMENTEDIDEAL_DUNDER_INIT,
    MODULEIMPLEMENTEDIDEAL_CONTAINS_ELEM,
    MODULEIMPLEMENTEDIDEAL_CONTAINS_IDEAL,
    MODULEIMPLEMENTEDIDEAL_INTERSECT,
    MODULEIMPLEMENTEDIDEAL_QUOTIENT,
    MODULEIMPLEMENTEDIDEAL_UNION,
    MODULEIMPLEMENTEDIDEAL_IS_ZERO,
    MODULEIMPLEMENTEDIDEAL_IS_WHOLE_RING,
    MODULEIMPLEMENTEDIDEAL_DUNDER_REPR,
    MODULEIMPLEMENTEDIDEAL_PRODUCT,
    MODULEIMPLEMENTEDIDEAL_IN_TERMS_OF_GENERATORS,
    MODULEIMPLEMENTEDIDEAL_REDUCE_ELEMENT,
}

pub static CLASS: class::ClassSpec = class::ClassSpec {
    key: "sympy.polys.agca.ideals.ModuleImplementedIdeal",
    name: "ModuleImplementedIdeal",
    module: "sympy.polys.agca.ideals",
    properties: &[class::Property {
        name: "gens",
        get: super::agca_ideal_support13::gens,
        set: None,
    }],
    methods: &[
        &MODULEIMPLEMENTEDIDEAL_DUNDER_INIT,
        &MODULEIMPLEMENTEDIDEAL_CONTAINS_ELEM,
        &MODULEIMPLEMENTEDIDEAL_CONTAINS_IDEAL,
        &MODULEIMPLEMENTEDIDEAL_INTERSECT,
        &MODULEIMPLEMENTEDIDEAL_QUOTIENT,
        &MODULEIMPLEMENTEDIDEAL_UNION,
        &MODULEIMPLEMENTEDIDEAL_IS_ZERO,
        &MODULEIMPLEMENTEDIDEAL_IS_WHOLE_RING,
        &MODULEIMPLEMENTEDIDEAL_DUNDER_REPR,
        &MODULEIMPLEMENTEDIDEAL_PRODUCT,
        &MODULEIMPLEMENTEDIDEAL_IN_TERMS_OF_GENERATORS,
        &MODULEIMPLEMENTEDIDEAL_REDUCE_ELEMENT,
    ],
};
static SHAPE: class::Shape = class::Shape {
    class: &CLASS,
    layout: class::Layout::Dict,
    mro: &[&super::agca_ideal13::CLASS],
};
crate::register_classes! {CLASS,}
crate::register_shapes! {SHAPE,}
