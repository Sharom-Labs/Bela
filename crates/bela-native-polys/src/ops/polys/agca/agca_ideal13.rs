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

/// `_contains_elem(self, x)`
pub static IDEAL_CONTAINS_ELEM: Op = Op::method(
    "Ideal._contains_elem",
    "sympy.polys.agca.ideals.Ideal._contains_elem",
    "Ideal",
    &[pos("self", Ty::Any), pos("x", Ty::Any)],
    Ty::Any,
    ideal_contains_elem,
)
.borrow_objects();

fn ideal_contains_elem(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    super::agca_ideal_support13::run(c, a, "_contains_elem")
}

/// `_contains_ideal(self, I)`
pub static IDEAL_CONTAINS_IDEAL: Op = Op::method(
    "Ideal._contains_ideal",
    "sympy.polys.agca.ideals.Ideal._contains_ideal",
    "Ideal",
    &[pos("self", Ty::Any), pos("I", Ty::Any)],
    Ty::Any,
    ideal_contains_ideal,
)
.borrow_objects();

fn ideal_contains_ideal(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    super::agca_ideal_support13::run(c, a, "_contains_ideal")
}

/// `_quotient(self, J)`
pub static IDEAL_QUOTIENT: Op = Op::method(
    "Ideal._quotient",
    "sympy.polys.agca.ideals.Ideal._quotient",
    "Ideal",
    &[pos("self", Ty::Any), pos("J", Ty::Any)],
    Ty::Any,
    ideal_quotient,
)
.borrow_objects();

fn ideal_quotient(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    super::agca_ideal_support13::run(c, a, "_quotient")
}

/// `_intersect(self, J)`
pub static IDEAL_INTERSECT: Op = Op::method(
    "Ideal._intersect",
    "sympy.polys.agca.ideals.Ideal._intersect",
    "Ideal",
    &[pos("self", Ty::Any), pos("J", Ty::Any)],
    Ty::Any,
    ideal_intersect,
)
.borrow_objects();

fn ideal_intersect(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    super::agca_ideal_support13::run(c, a, "_intersect")
}

/// `is_whole_ring(self)`
pub static IDEAL_IS_WHOLE_RING: Op = Op::method(
    "Ideal.is_whole_ring",
    "sympy.polys.agca.ideals.Ideal.is_whole_ring",
    "Ideal",
    &[pos("self", Ty::Any)],
    Ty::Any,
    ideal_is_whole_ring,
)
.borrow_objects();

fn ideal_is_whole_ring(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    super::agca_ideal_support13::run(c, a, "is_whole_ring")
}

/// `is_zero(self)`
pub static IDEAL_IS_ZERO: Op = Op::method(
    "Ideal.is_zero",
    "sympy.polys.agca.ideals.Ideal.is_zero",
    "Ideal",
    &[pos("self", Ty::Any)],
    Ty::Any,
    ideal_is_zero,
)
.borrow_objects();

fn ideal_is_zero(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    super::agca_ideal_support13::run(c, a, "is_zero")
}

/// `_equals(self, J)`
pub static IDEAL_EQUALS: Op = Op::method(
    "Ideal._equals",
    "sympy.polys.agca.ideals.Ideal._equals",
    "Ideal",
    &[pos("self", Ty::Any), pos("J", Ty::Any)],
    Ty::Any,
    ideal_equals,
)
.borrow_objects();

fn ideal_equals(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    super::agca_ideal_support13::run(c, a, "_equals")
}

/// `is_prime(self)`
pub static IDEAL_IS_PRIME: Op = Op::method(
    "Ideal.is_prime",
    "sympy.polys.agca.ideals.Ideal.is_prime",
    "Ideal",
    &[pos("self", Ty::Any)],
    Ty::Any,
    ideal_is_prime,
)
.borrow_objects();

fn ideal_is_prime(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    super::agca_ideal_support13::run(c, a, "is_prime")
}

/// `is_maximal(self)`
pub static IDEAL_IS_MAXIMAL: Op = Op::method(
    "Ideal.is_maximal",
    "sympy.polys.agca.ideals.Ideal.is_maximal",
    "Ideal",
    &[pos("self", Ty::Any)],
    Ty::Any,
    ideal_is_maximal,
)
.borrow_objects();

fn ideal_is_maximal(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    super::agca_ideal_support13::run(c, a, "is_maximal")
}

/// `is_radical(self)`
pub static IDEAL_IS_RADICAL: Op = Op::method(
    "Ideal.is_radical",
    "sympy.polys.agca.ideals.Ideal.is_radical",
    "Ideal",
    &[pos("self", Ty::Any)],
    Ty::Any,
    ideal_is_radical,
)
.borrow_objects();

fn ideal_is_radical(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    super::agca_ideal_support13::run(c, a, "is_radical")
}

/// `is_primary(self)`
pub static IDEAL_IS_PRIMARY: Op = Op::method(
    "Ideal.is_primary",
    "sympy.polys.agca.ideals.Ideal.is_primary",
    "Ideal",
    &[pos("self", Ty::Any)],
    Ty::Any,
    ideal_is_primary,
)
.borrow_objects();

fn ideal_is_primary(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    super::agca_ideal_support13::run(c, a, "is_primary")
}

/// `is_principal(self)`
pub static IDEAL_IS_PRINCIPAL: Op = Op::method(
    "Ideal.is_principal",
    "sympy.polys.agca.ideals.Ideal.is_principal",
    "Ideal",
    &[pos("self", Ty::Any)],
    Ty::Any,
    ideal_is_principal,
)
.borrow_objects();

fn ideal_is_principal(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    super::agca_ideal_support13::run(c, a, "is_principal")
}

/// `radical(self)`
pub static IDEAL_RADICAL: Op = Op::method(
    "Ideal.radical",
    "sympy.polys.agca.ideals.Ideal.radical",
    "Ideal",
    &[pos("self", Ty::Any)],
    Ty::Any,
    ideal_radical,
)
.borrow_objects();

fn ideal_radical(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    super::agca_ideal_support13::run(c, a, "radical")
}

/// `depth(self)`
pub static IDEAL_DEPTH: Op = Op::method(
    "Ideal.depth",
    "sympy.polys.agca.ideals.Ideal.depth",
    "Ideal",
    &[pos("self", Ty::Any)],
    Ty::Any,
    ideal_depth,
)
.borrow_objects();

fn ideal_depth(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    super::agca_ideal_support13::run(c, a, "depth")
}

/// `height(self)`
pub static IDEAL_HEIGHT: Op = Op::method(
    "Ideal.height",
    "sympy.polys.agca.ideals.Ideal.height",
    "Ideal",
    &[pos("self", Ty::Any)],
    Ty::Any,
    ideal_height,
)
.borrow_objects();

fn ideal_height(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    super::agca_ideal_support13::run(c, a, "height")
}

/// `__init__(self, ring)`
pub static IDEAL_DUNDER_INIT: Op = Op::method(
    "Ideal.__init__",
    "sympy.polys.agca.ideals.Ideal.__init__",
    "Ideal",
    &[pos("self", Ty::Any), pos("ring", Ty::Any)],
    Ty::Any,
    ideal_dunder_init,
)
.borrow_objects();

fn ideal_dunder_init(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    super::agca_ideal_support13::run(c, a, "__init__")
}

/// `_check_ideal(self, J)`
pub static IDEAL_CHECK_IDEAL: Op = Op::method(
    "Ideal._check_ideal",
    "sympy.polys.agca.ideals.Ideal._check_ideal",
    "Ideal",
    &[pos("self", Ty::Any), pos("J", Ty::Any)],
    Ty::Any,
    ideal_check_ideal,
)
.borrow_objects();

fn ideal_check_ideal(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    super::agca_ideal_support13::run(c, a, "_check_ideal")
}

/// `contains(self, elem)`
pub static IDEAL_CONTAINS: Op = Op::method(
    "Ideal.contains",
    "sympy.polys.agca.ideals.Ideal.contains",
    "Ideal",
    &[pos("self", Ty::Any), pos("elem", Ty::Any)],
    Ty::Any,
    ideal_contains,
)
.borrow_objects();

fn ideal_contains(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    super::agca_ideal_support13::run(c, a, "contains")
}

/// `subset(self, other)`
pub static IDEAL_SUBSET: Op = Op::method(
    "Ideal.subset",
    "sympy.polys.agca.ideals.Ideal.subset",
    "Ideal",
    &[pos("self", Ty::Any), pos("other", Ty::Any)],
    Ty::Any,
    ideal_subset,
)
.borrow_objects();

fn ideal_subset(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    super::agca_ideal_support13::run(c, a, "subset")
}

/// `quotient(self, J, **opts)`
pub static IDEAL_QUOTIENT_METHOD: Op = Op::method(
    "Ideal.quotient",
    "sympy.polys.agca.ideals.Ideal.quotient",
    "Ideal",
    &[pos("self", Ty::Any), pos("J", Ty::Any), varkw("opts")],
    Ty::Any,
    ideal_quotient_method,
)
.borrow_objects();

fn ideal_quotient_method(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    super::agca_ideal_support13::run(c, a, "quotient")
}

/// `intersect(self, J)`
pub static IDEAL_INTERSECT_METHOD: Op = Op::method(
    "Ideal.intersect",
    "sympy.polys.agca.ideals.Ideal.intersect",
    "Ideal",
    &[pos("self", Ty::Any), pos("J", Ty::Any)],
    Ty::Any,
    ideal_intersect_method,
)
.borrow_objects();

fn ideal_intersect_method(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    super::agca_ideal_support13::run(c, a, "intersect")
}

/// `saturate(self, J)`
pub static IDEAL_SATURATE: Op = Op::method(
    "Ideal.saturate",
    "sympy.polys.agca.ideals.Ideal.saturate",
    "Ideal",
    &[pos("self", Ty::Any), pos("J", Ty::Any)],
    Ty::Any,
    ideal_saturate,
)
.borrow_objects();

fn ideal_saturate(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    super::agca_ideal_support13::run(c, a, "saturate")
}

/// `union(self, J)`
pub static IDEAL_UNION: Op = Op::method(
    "Ideal.union",
    "sympy.polys.agca.ideals.Ideal.union",
    "Ideal",
    &[pos("self", Ty::Any), pos("J", Ty::Any)],
    Ty::Any,
    ideal_union,
)
.borrow_objects();

fn ideal_union(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    super::agca_ideal_support13::run(c, a, "union")
}

/// `product(self, J)`
pub static IDEAL_PRODUCT: Op = Op::method(
    "Ideal.product",
    "sympy.polys.agca.ideals.Ideal.product",
    "Ideal",
    &[pos("self", Ty::Any), pos("J", Ty::Any)],
    Ty::Any,
    ideal_product,
)
.borrow_objects();

fn ideal_product(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    super::agca_ideal_support13::run(c, a, "product")
}

/// `reduce_element(self, x)`
pub static IDEAL_REDUCE_ELEMENT: Op = Op::method(
    "Ideal.reduce_element",
    "sympy.polys.agca.ideals.Ideal.reduce_element",
    "Ideal",
    &[pos("self", Ty::Any), pos("x", Ty::Any)],
    Ty::Any,
    ideal_reduce_element,
)
.borrow_objects();

fn ideal_reduce_element(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    super::agca_ideal_support13::run(c, a, "reduce_element")
}

/// `__add__(self, e)`
pub static IDEAL_DUNDER_ADD: Op = Op::method(
    "Ideal.__add__",
    "sympy.polys.agca.ideals.Ideal.__add__",
    "Ideal",
    &[pos("self", Ty::Any), pos("e", Ty::Any)],
    Ty::Any,
    ideal_dunder_add,
)
.borrow_objects();

fn ideal_dunder_add(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    super::agca_ideal_support13::run(c, a, "__add__")
}

/// `__radd__(self, e)`
pub static IDEAL_DUNDER_RADD: Op = Op::method(
    "Ideal.__radd__",
    "sympy.polys.agca.ideals.Ideal.__radd__",
    "Ideal",
    &[pos("self", Ty::Any), pos("e", Ty::Any)],
    Ty::Any,
    ideal_dunder_radd,
)
.borrow_objects();

fn ideal_dunder_radd(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    super::agca_ideal_support13::run(c, a, "__radd__")
}

/// `__mul__(self, e)`
pub static IDEAL_DUNDER_MUL: Op = Op::method(
    "Ideal.__mul__",
    "sympy.polys.agca.ideals.Ideal.__mul__",
    "Ideal",
    &[pos("self", Ty::Any), pos("e", Ty::Any)],
    Ty::Any,
    ideal_dunder_mul,
)
.borrow_objects();

fn ideal_dunder_mul(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    super::agca_ideal_support13::run(c, a, "__mul__")
}

/// `__rmul__(self, e)`
pub static IDEAL_DUNDER_RMUL: Op = Op::method(
    "Ideal.__rmul__",
    "sympy.polys.agca.ideals.Ideal.__rmul__",
    "Ideal",
    &[pos("self", Ty::Any), pos("e", Ty::Any)],
    Ty::Any,
    ideal_dunder_rmul,
)
.borrow_objects();

fn ideal_dunder_rmul(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    super::agca_ideal_support13::run(c, a, "__rmul__")
}

/// `_zeroth_power(self)`
pub static IDEAL_ZEROTH_POWER: Op = Op::method(
    "Ideal._zeroth_power",
    "sympy.polys.agca.ideals.Ideal._zeroth_power",
    "Ideal",
    &[pos("self", Ty::Any)],
    Ty::Any,
    ideal_zeroth_power,
)
.borrow_objects();

fn ideal_zeroth_power(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    super::agca_ideal_support13::run(c, a, "_zeroth_power")
}

/// `_first_power(self)`
pub static IDEAL_FIRST_POWER: Op = Op::method(
    "Ideal._first_power",
    "sympy.polys.agca.ideals.Ideal._first_power",
    "Ideal",
    &[pos("self", Ty::Any)],
    Ty::Any,
    ideal_first_power,
)
.borrow_objects();

fn ideal_first_power(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    super::agca_ideal_support13::run(c, a, "_first_power")
}

/// `__eq__(self, e)`
pub static IDEAL_DUNDER_EQ: Op = Op::method(
    "Ideal.__eq__",
    "sympy.polys.agca.ideals.Ideal.__eq__",
    "Ideal",
    &[pos("self", Ty::Any), pos("e", Ty::Any)],
    Ty::Any,
    ideal_dunder_eq,
)
.borrow_objects();

fn ideal_dunder_eq(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    super::agca_ideal_support13::run(c, a, "__eq__")
}

/// `__ne__(self, e)`
pub static IDEAL_DUNDER_NE: Op = Op::method(
    "Ideal.__ne__",
    "sympy.polys.agca.ideals.Ideal.__ne__",
    "Ideal",
    &[pos("self", Ty::Any), pos("e", Ty::Any)],
    Ty::Any,
    ideal_dunder_ne,
)
.borrow_objects();

fn ideal_dunder_ne(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    super::agca_ideal_support13::run(c, a, "__ne__")
}

crate::register_ops! {
    IDEAL_CONTAINS_ELEM,
    IDEAL_CONTAINS_IDEAL,
    IDEAL_QUOTIENT,
    IDEAL_INTERSECT,
    IDEAL_IS_WHOLE_RING,
    IDEAL_IS_ZERO,
    IDEAL_EQUALS,
    IDEAL_IS_PRIME,
    IDEAL_IS_MAXIMAL,
    IDEAL_IS_RADICAL,
    IDEAL_IS_PRIMARY,
    IDEAL_IS_PRINCIPAL,
    IDEAL_RADICAL,
    IDEAL_DEPTH,
    IDEAL_HEIGHT,
    IDEAL_DUNDER_INIT,
    IDEAL_CHECK_IDEAL,
    IDEAL_CONTAINS,
    IDEAL_SUBSET,
    IDEAL_QUOTIENT_METHOD,
    IDEAL_INTERSECT_METHOD,
    IDEAL_SATURATE,
    IDEAL_UNION,
    IDEAL_PRODUCT,
    IDEAL_REDUCE_ELEMENT,
    IDEAL_DUNDER_ADD,
    IDEAL_DUNDER_RADD,
    IDEAL_DUNDER_MUL,
    IDEAL_DUNDER_RMUL,
    IDEAL_ZEROTH_POWER,
    IDEAL_FIRST_POWER,
    IDEAL_DUNDER_EQ,
    IDEAL_DUNDER_NE,
}

pub static CLASS: class::ClassSpec = class::ClassSpec {
    key: "sympy.polys.agca.ideals.Ideal",
    name: "Ideal",
    module: "sympy.polys.agca.ideals",
    properties: &[],
    methods: &[
        &IDEAL_CONTAINS_ELEM,
        &IDEAL_CONTAINS_IDEAL,
        &IDEAL_QUOTIENT,
        &IDEAL_INTERSECT,
        &IDEAL_IS_WHOLE_RING,
        &IDEAL_IS_ZERO,
        &IDEAL_EQUALS,
        &IDEAL_IS_PRIME,
        &IDEAL_IS_MAXIMAL,
        &IDEAL_IS_RADICAL,
        &IDEAL_IS_PRIMARY,
        &IDEAL_IS_PRINCIPAL,
        &IDEAL_RADICAL,
        &IDEAL_DEPTH,
        &IDEAL_HEIGHT,
        &IDEAL_DUNDER_INIT,
        &IDEAL_CHECK_IDEAL,
        &IDEAL_CONTAINS,
        &IDEAL_SUBSET,
        &IDEAL_QUOTIENT_METHOD,
        &IDEAL_INTERSECT_METHOD,
        &IDEAL_SATURATE,
        &IDEAL_UNION,
        &IDEAL_PRODUCT,
        &IDEAL_REDUCE_ELEMENT,
        &IDEAL_DUNDER_ADD,
        &IDEAL_DUNDER_RADD,
        &IDEAL_DUNDER_MUL,
        &IDEAL_DUNDER_RMUL,
        &IDEAL_ZEROTH_POWER,
        &IDEAL_FIRST_POWER,
        &IDEAL_DUNDER_EQ,
        &IDEAL_DUNDER_NE,
    ],
};
static SHAPE: class::Shape = class::Shape {
    class: &CLASS,
    layout: class::Layout::Dict,
    mro: &[&super::integer_powerable9::CLASS],
};
crate::register_classes! {CLASS,}
crate::register_shapes! {SHAPE,}
