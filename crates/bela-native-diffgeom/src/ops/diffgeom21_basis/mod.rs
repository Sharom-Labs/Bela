//! Shared-table operations of `sympy.diffgeom.diffgeom` and related.
//!
//! Scaffolded by `just new-op`; registered by `register_ops!` below.

#![allow(clippy::unnecessary_wraps)]

use super::diffgeom21_model as model;
use crate::bind::Args;
use crate::context::Ctx;
use crate::error::Result;
use crate::object::attr;
use crate::op::{Op, Ty, pos};
use crate::value::Value;
use bela_core::Integer;

/// `base_scalar(self, coord_index)`
pub static COORDSYSTEM_BASE_SCALAR: Op = Op::method(
    "CoordSystem.base_scalar",
    "sympy.diffgeom.diffgeom.CoordSystem.base_scalar",
    "CoordSystem",
    &[pos("self", Ty::Any), pos("coord_index", Ty::Any)],
    Ty::Any,
    coordsystem_base_scalar,
)
.borrow_objects();

fn coordsystem_base_scalar(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    model::construct(c, "BaseScalarField", vec![a.value(0), a.value(1)])
}

/// `base_scalars(self)`
pub static COORDSYSTEM_BASE_SCALARS: Op = Op::method(
    "CoordSystem.base_scalars",
    "sympy.diffgeom.diffgeom.CoordSystem.base_scalars",
    "CoordSystem",
    &[pos("self", Ty::Any)],
    Ty::Any,
    coordsystem_base_scalars,
)
.borrow_objects();

fn coordsystem_base_scalars(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    all(c, &a.value(0), "base_scalar")
}

/// `base_vector(self, coord_index)`
pub static COORDSYSTEM_BASE_VECTOR: Op = Op::method(
    "CoordSystem.base_vector",
    "sympy.diffgeom.diffgeom.CoordSystem.base_vector",
    "CoordSystem",
    &[pos("self", Ty::Any), pos("coord_index", Ty::Any)],
    Ty::Any,
    coordsystem_base_vector,
)
.borrow_objects();

fn coordsystem_base_vector(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    model::construct(c, "BaseVectorField", vec![a.value(0), a.value(1)])
}

/// `base_vectors(self)`
pub static COORDSYSTEM_BASE_VECTORS: Op = Op::method(
    "CoordSystem.base_vectors",
    "sympy.diffgeom.diffgeom.CoordSystem.base_vectors",
    "CoordSystem",
    &[pos("self", Ty::Any)],
    Ty::Any,
    coordsystem_base_vectors,
)
.borrow_objects();

fn coordsystem_base_vectors(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    all(c, &a.value(0), "base_vector")
}

/// `base_oneform(self, coord_index)`
pub static COORDSYSTEM_BASE_ONEFORM: Op = Op::method(
    "CoordSystem.base_oneform",
    "sympy.diffgeom.diffgeom.CoordSystem.base_oneform",
    "CoordSystem",
    &[pos("self", Ty::Any), pos("coord_index", Ty::Any)],
    Ty::Any,
    coordsystem_base_oneform,
)
.borrow_objects();

fn coordsystem_base_oneform(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let constructor = model::resolve(c, "Differential")?;
    let scalar = attr::call(c, &a.value(0), "coord_function", vec![a.value(1)])?;
    c.host.call_object(&constructor, vec![scalar])
}

/// `base_oneforms(self)`
pub static COORDSYSTEM_BASE_ONEFORMS: Op = Op::method(
    "CoordSystem.base_oneforms",
    "sympy.diffgeom.diffgeom.CoordSystem.base_oneforms",
    "CoordSystem",
    &[pos("self", Ty::Any)],
    Ty::Any,
    coordsystem_base_oneforms,
)
.borrow_objects();

fn coordsystem_base_oneforms(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    all(c, &a.value(0), "base_oneform")
}

crate::register_ops! {
    COORDSYSTEM_BASE_SCALAR,
    COORDSYSTEM_BASE_SCALARS,
    COORDSYSTEM_BASE_VECTOR,
    COORDSYSTEM_BASE_VECTORS,
    COORDSYSTEM_BASE_ONEFORM,
    COORDSYSTEM_BASE_ONEFORMS,
}

/// Keep the live selector call per index, including dimension's __index__.
fn all(c: &Ctx<'_>, receiver: &Value, method: &str) -> Result<Value> {
    let size = c.host.index_integer(&attr::get(c, receiver, "dim")?)?;
    let mut index = Integer::from(0);
    let mut values = Vec::new();
    while index < size {
        c.host.check_runtime_signals()?;
        values.push(attr::call(
            c,
            receiver,
            method,
            vec![Value::Int(index.clone())],
        )?);
        index = index.add(&Integer::from(1));
    }
    Ok(Value::List(values))
}
