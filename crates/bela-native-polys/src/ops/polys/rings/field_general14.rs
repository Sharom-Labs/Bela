//! Shared-table operations of `sympy.polys.fields` and related.
//!
//! Scaffolded by `just new-op --class`; public registration awaits family cutover.

#![allow(clippy::unnecessary_wraps)]

#[allow(unused_imports)]
use crate::ValueExt as _;
use crate::bind::Args;
use crate::context::Ctx;
use crate::error::Result;
use crate::object::{
    attr,
    class::{ClassSpec, Layout, Shape},
    instance,
};
use crate::op::{Op, Ty, pos};
use crate::value::Value;
#[allow(unused_imports)]
use crate::{CtxPolysExt as _, HostPolysExt as _, ValueExt as _};
use std::sync::Arc;
use bela_polys::rings::PolyRing;

/// `__getnewargs__(self)`
pub static FRACFIELD_DUNDER_GETNEWARGS: Op = Op::method(
    "FracField.__getnewargs__",
    "sympy.polys.fields.FracField.__getnewargs__",
    "FracField",
    &[pos("self", Ty::Any)],
    Ty::Any,
    fracfield_dunder_getnewargs,
)
.borrow_objects();

pub fn fracfield_dunder_getnewargs(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let this = a.value(0);
    Ok(Value::Tuple(vec![
        attr::get(c, &this, "symbols")?,
        attr::get(c, &this, "domain")?,
        attr::get(c, &this, "order")?,
    ]))
}

/// `__hash__(self)`
pub static FRACFIELD_DUNDER_HASH: Op = Op::method(
    "FracField.__hash__",
    "sympy.polys.fields.FracField.__hash__",
    "FracField",
    &[pos("self", Ty::Any)],
    Ty::Any,
    fracfield_dunder_hash,
)
.cached_hash("_hash")
.borrow_objects();

pub fn fracfield_dunder_hash(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    attr::get(c, &a.value(0), "_hash")
}

/// `__eq__(self, other)`
pub static FRACFIELD_DUNDER_EQ: Op = Op::method(
    "FracField.__eq__",
    "sympy.polys.fields.FracField.__eq__",
    "FracField",
    &[pos("self", Ty::Any), pos("other", Ty::Any)],
    Ty::Any,
    fracfield_dunder_eq,
)
.borrow_objects();

pub fn fracfield_dunder_eq(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let this = a.value(0);
    let other = a.value(1);
    let test = super::ring_general14::source_instance_of(
        c,
        &other,
        "sympy.polys.fields",
        "FracField",
        &CLASS,
    )?;
    if !c.host.truthy(&test)? {
        return Ok(test);
    }
    let fields = ["symbols", "ngens", "domain", "order"];
    let mut left = Vec::new();
    for name in fields {
        left.push(attr::get(c, &this, name)?);
    }
    let mut right = Vec::new();
    for name in fields {
        right.push(attr::get(c, &other, name)?);
    }
    crate::object::compare::rich_equal(c, &Value::Tuple(left), &Value::Tuple(right))
}

/// `__ne__(self, other)`
pub static FRACFIELD_DUNDER_NE: Op = Op::method(
    "FracField.__ne__",
    "sympy.polys.fields.FracField.__ne__",
    "FracField",
    &[pos("self", Ty::Any), pos("other", Ty::Any)],
    Ty::Any,
    fracfield_dunder_ne,
)
.borrow_objects();

pub fn fracfield_dunder_ne(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    Ok(Value::Bool(!c.host.truthy(
        &crate::object::compare::rich_equal(c, &a.value(0), &a.value(1))?,
    )?))
}

/// `is_element(self, element)`
pub static FRACFIELD_IS_ELEMENT: Op = Op::method(
    "FracField.is_element",
    "sympy.polys.fields.FracField.is_element",
    "FracField",
    &[pos("self", Ty::Any), pos("element", Ty::Any)],
    Ty::Any,
    fracfield_is_element,
)
.borrow_objects();

pub fn fracfield_is_element(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    if let Some((ring, true)) = crate::models::transport::ring(&(a.value(0))) {
        let expected = bela_polys::domain::Dom::Frac(ring.clone());
        return Ok(Value::Bool(
            crate::elements::element_of(c, &a.value(1))?
                .is_some_and(|(domain, _)| domain == expected),
        ));
    }
    let element = super::fraction_views60::source_owner(c, a.value(1))?;
    let test = super::ring_general14::source_instance_of(
        c,
        &element,
        "sympy.polys.fields",
        "FracElement",
        &super::fraction_element_general14::CLASS,
    )?;
    if !c.host.truthy(&test)? {
        return Ok(test);
    }
    crate::object::compare::rich_equal(c, &attr::get(c, &element, "field")?, &a.value(0))
}

/// `to_ring(self)`
pub static FRACFIELD_TO_RING: Op = Op::method(
    "FracField.to_ring",
    "sympy.polys.fields.FracField.to_ring",
    "FracField",
    &[pos("self", Ty::Any)],
    Ty::Any,
    fracfield_to_ring,
)
.borrow_objects();

pub fn fracfield_to_ring(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    attr::get(c, &a.value(0), "ring")
}

pub static CLASS: ClassSpec = ClassSpec {
    key: "sympy.polys.fields.FracField",
    name: "FracField",
    module: "sympy.polys.fields",
    properties: &[],
    methods: &[
        &FRACFIELD_DUNDER_GETNEWARGS,
        &FRACFIELD_DUNDER_HASH,
        &FRACFIELD_DUNDER_EQ,
        &FRACFIELD_DUNDER_NE,
        &FRACFIELD_IS_ELEMENT,
        &FRACFIELD_TO_RING,
    ],
};
pub static SHAPE: Shape = Shape {
    class: &CLASS,
    layout: Layout::Dict,
    mro: &[],
};
crate::register_shapes! { SHAPE, }
crate::register_classes! { CLASS, }

pub fn snapshot(c: &Ctx<'_>, value: &Value) -> Result<Option<Arc<PolyRing>>> {
    let shared = match value {
        Value::Shared(object) => Some(object.clone()),
        _ => c.host.general_instance(value)?,
    };
    let Some(shared) = shared else {
        return Ok(None);
    };
    let source = Value::Shared(shared);
    let Some(state) = instance::of(&source) else {
        return Ok(None);
    };
    if !std::ptr::eq(instance::spec(&state)?, &CLASS) {
        return Ok(None);
    }
    let core = super::ring_general14::definition(c, value)?;
    let source = state.object();
    super::parents::remember_source(&core, true, &source);
    c.retain_source(source);
    Ok(Some(core))
}

crate::register_ops! {
    FRACFIELD_DUNDER_GETNEWARGS, FRACFIELD_DUNDER_HASH, FRACFIELD_DUNDER_EQ, FRACFIELD_DUNDER_NE,
}
