//! Shared-table operations of `sympy.diffgeom.diffgeom` and related.
//!
//! Scaffolded by `just new-op`; registered by `register_ops!` below.

#![allow(clippy::unnecessary_wraps)]
#[allow(unused_imports)]
use bela_vector::prelude::*;

use super::diffgeom21_model as model;
use crate::bind::Args;
use crate::context::Ctx;
use crate::error::Result;
use crate::object::attr;
use crate::op::{Lit, Op, Ty, opt, pos};
use crate::value::Value;

/// `transformation(self, sys)`
pub static COORDSYSTEM_TRANSFORMATION: Op = Op::method(
    "CoordSystem.transformation",
    "sympy.diffgeom.diffgeom.CoordSystem.transformation",
    "CoordSystem",
    &[pos("self", Ty::Any), pos("sys", Ty::Any)],
    Ty::Any,
    coordsystem_transformation,
)
.borrow_objects();

fn coordsystem_transformation(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    // Source obtains the signature and both names before comparing systems
    // or projecting a mathematical transformation. In particular, an invalid
    // target must fail at sys.name, not be implicitly sympified by the core.
    let args = attr::get(c, &a.value(0), "args")?;
    let _signature = crate::object::slot::get_item(c, &args, &Value::int(2))?;
    let source_name = attr::get(c, &a.value(0), "name")?;
    let target_name = attr::get(c, &a.value(1), "name")?;
    let classes = model::classes();
    let source = model::node(c, &a.value(0))?;
    let target = model::node(c, &a.value(1))?;
    if model::role(&target) != Some(bela_diffgeom::Role::CoordSystem) {
        // An unrelated Basic may have .name (Symbol is the common example).
        // The source searches the relation graph by those actual names, not
        // by indexing the unrelated Basic as if it were a coordinate system.
        // Keep name key types: Python str is not SymPy's immutable Str atom.
        let graph = crate::object::dict::new(crate::object::dict::Flavor::Dict);
        for relation in source.args()[3].args() {
            for name in relation.args()[0].args() {
                crate::object::dict::set_item(c, &graph, Value::Expr(name.clone()), Value::None)?;
            }
        }
        crate::object::dict::get_item(c, &graph, &source_name)?;
        crate::object::dict::get_item(c, &graph, &target_name)?;
        let key = c
            .core
            .tuple(&[model::node(c, &source_name)?, model::node(c, &target_name)?])?;
        for relation in source.args()[3].args() {
            if relation.args()[0] == key {
                let entries = relation.args()[1].args().to_vec();
                let matrix = bela_core::matrix_data::Matrix::new(
                    entries.len(),
                    usize::from(!entries.is_empty()),
                    entries,
                );
                return Ok(Value::Expr(
                    c.core
                        .lambda_new(&source.args()[2], &c.core.matrix_arg(&matrix))?,
                ));
            }
        }
        return Err(bela_core::Error::Type("expected a coordinate system".into()).into());
    }
    let (signature, entries) =
        bela_diffgeom::Dg::new(c.core, &classes).transformation(&source, &target)?;
    let matrix = if c.truthy(&model::compare(c, &a.value(0), &a.value(1), false)?)? {
        model::matrix_input(c, &attr::get(c, &a.value(0), "symbols")?)?
    } else {
        let columns = usize::from(!entries.is_empty());
        bela_core::matrix_data::Matrix::new(entries.len(), columns, entries)
    };
    Ok(Value::Expr(c.core.lambda_new(
        &c.core.tuple(&signature)?,
        &c.core.matrix_arg(&matrix),
    )?))
}

/// `transform(self, sys, coordinates=None)`
pub static COORDSYSTEM_TRANSFORM: Op = Op::method(
    "CoordSystem.transform",
    "sympy.diffgeom.diffgeom.CoordSystem.transform",
    "CoordSystem",
    &[
        pos("self", Ty::Any),
        pos("sys", Ty::Any),
        opt("coordinates", Ty::Any, Lit::None),
    ],
    Ty::Any,
    coordsystem_transform,
)
.borrow_objects();

fn coordsystem_transform(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let coordinates = if c.host.same_object(&a.value(2), &Value::None) {
        attr::get(c, &a.value(0), "symbols")?
    } else {
        a.value(2)
    };
    if c.truthy(&model::compare(c, &a.value(0), &a.value(1), true)?)? {
        let transformation = attr::call(c, &a.value(0), "transformation", vec![a.value(1)])?;
        c.host.call_object(
            &transformation,
            crate::object::iter::items(c, &coordinates)?,
        )
    } else {
        Ok(Value::Expr(
            c.core.matrix_arg(&model::matrix_input(c, &coordinates)?),
        ))
    }
}

crate::register_ops! {
    COORDSYSTEM_TRANSFORMATION,
    COORDSYSTEM_TRANSFORM,
}
