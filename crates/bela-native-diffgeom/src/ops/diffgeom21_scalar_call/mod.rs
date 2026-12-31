//! Shared-table operations of `sympy.diffgeom.diffgeom` and related.
//!
//! Scaffolded by `just new-op`; registered by `register_ops!` below.

#![allow(clippy::unnecessary_wraps)]

use super::diffgeom21_model as model;
use crate::bind::Args;
use crate::context::Ctx;
use crate::error::Result;
use crate::object::{attr, slot};
use crate::op::{Op, Ty, pos, varargs};
use crate::value::Value;
use bela_core::Error;

/// `__call__(self, *args)`
pub static BASESCALARFIELD_DUNDER_CALL: Op = Op::method(
    "BaseScalarField.__call__",
    "sympy.diffgeom.diffgeom.BaseScalarField.__call__",
    "BaseScalarField",
    &[pos("self", Ty::Any), varargs("args", Ty::Any)],
    Ty::Any,
    basescalarfield_dunder_call,
)
.borrow_objects();

fn basescalarfield_dunder_call(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let args = &a.varargs;
    let Some(point) = args.first() else {
        return Err(Error::Index("tuple index out of range".into()).into());
    };
    if args.len() != 1 {
        return Ok(a.value(0));
    }
    let point_class = model::resolve(c, "Point")?;
    if !c.host.instance_of(point, &point_class)? {
        return Ok(a.value(0));
    }
    let system = attr::get(c, &a.value(0), "_coord_sys")?;
    let coords = attr::call(c, point, "coords", vec![system])?;
    // Source resolves simplify before evaluating the subscript argument.
    let simplify = if c.host.exports_containers() {
        Some(
            c.host
                .module_value(model::MODULE, "simplify", Value::None)?,
        )
    } else {
        None
    };
    let index = attr::get(c, &a.value(0), "_index")?;
    let coordinate = if matches!(coords, Value::Expr(_))
        && crate::owner::boolean_host(c.host, "matrix.is-base", &coords)
    {
        let matrix = model::matrix_input(c, &coords)?;
        let mut position = c.host.index_integer(&index)?;
        let len = bela_core::Integer::from(matrix.data.len() as i64);
        if position.is_negative() {
            position = position.add(&len);
        }
        let position = position
            .to_i64()
            .and_then(|i| usize::try_from(i).ok())
            .filter(|&i| i < matrix.data.len())
            .ok_or_else(|| Error::Index("index out of range".into()))?;
        Value::Expr(matrix.data[position].clone())
    } else {
        // Runtime matrices and custom coords results retain their live item
        // protocol; only a native immutable matrix uses flat row-major data.
        slot::get_item(c, &coords, &index)?
    };
    if let Some(simplify) = simplify {
        let simplified = bela_core::ext::simplify::for_engine(|| c.host.call_object(&simplify, vec![coordinate]))?;
        attr::call(c, &simplified, "doit", vec![])
    } else {
        let coordinate = model::node(c, &coordinate)?;
        Ok(Value::Expr(c.core.doit(
            &c.core.simplify(&coordinate, Default::default())?,
        )?))
    }
}

crate::register_ops! {
    BASESCALARFIELD_DUNDER_CALL,
}
