//! Kane state and source capability adapter over unchanged mechanics kernels.
mod adapter;
mod equations;
mod forces;
mod initialize;
mod linearize;
pub mod metadata;
mod properties;
use crate::object::{attr, base, slot};
use crate::ops::slim_ph6_util::*;
use crate::{Arith, Ctx, MatrixHost, Result, Value, raw_ops};
pub use metadata::CLASS;
use bela_core::matrix_data::Matrix;
use bela_core::{Error, Expr};
fn none(c: &Ctx<'_>, v: &Value) -> bool {
    crate::ops::slim_ph5_body::none(c, v)
}
fn own(c: &Ctx<'_>, v: Value) -> Result<Value> {
    crate::ops::slim_ph5_joint::matrix_owner(c, v)
}
fn binary(c: &Ctx<'_>, op: Arith, a: &Value, b: &Value) -> Result<Value> {
    use bela_native_matrix_support::matrix_support::is_matrix_base;
    if !c.host.exports_containers() && is_matrix_base(c, a) && is_matrix_base(c, b) {
        use bela_physics::mechanics::linearize::{add, mul, sub};
        let (a, b) = (c.host.matrix(a)?, c.host.matrix(b)?);
        return py_matrix(
            c,
            match op {
                Arith::Add => add(c.core, &a, &b)?,
                Arith::Sub => sub(c.core, &a, &b)?,
                Arith::Mul => mul(c.core, &a, &b)?,
            },
        );
    }
    raw_ops::binary(c, op, a, b)
}
fn negative(c: &Ctx<'_>, v: &Value) -> Result<Value> {
    if !c.host.exports_containers()
        && bela_native_matrix_support::matrix_support::is_matrix_base(c, v)
    {
        return py_matrix(c, c.core.matrix_neg(&c.host.matrix(v)?));
    }
    raw_ops::negate(c, v)
}
fn instance(c: &Ctx<'_>, v: &Value, name: &str) -> Result<bool> {
    let spec = match name {
        "ReferenceFrame" => &crate::ops::physics_vector_records::frame::CLASS,
        "Particle" => &crate::ops::slim_ph5_body::PARTICLE,
        "RigidBody" => &crate::ops::slim_ph5_rigid::CLASS,
        _ => unreachable!(),
    };
    let module = if name == "ReferenceFrame" {
        "sympy.physics.vector"
    } else {
        "sympy.physics.mechanics"
    };
    let cls = base::global_value(c, module, name, Value::ClassIdentity(spec.identity()))?;
    c.host.instance_of(v, &cls)
}
fn root_function(c: &Ctx<'_>, name: &'static str, args: Vec<Value>) -> Result<Value> {
    let f = base::global_value(c, "sympy", name, Value::Builtin(name))?;
    base::construct(c, &f, args, vec![])
}
fn validate(c: &Ctx<'_>, args: Vec<Value>) -> Result<Value> {
    let f = base::global_value(
        c,
        "sympy.physics.mechanics.functions",
        "_validate_coordinates",
        Value::Builtin("_validate_coordinates"),
    )?;
    base::construct(c, &f, args, vec![])
}
fn zero_map(c: &Ctx<'_>, v: &Value) -> Result<Value> {
    let d = new_dict(c)?;
    let it = c.host.iterator(v)?;
    while let Some(k) = c.host.next_object(&it)? {
        slot::set_item(c, &d, k, Value::int(0))?;
    }
    Ok(d)
}
fn xreplace(c: &Ctx<'_>, v: &Value, d: &Value) -> Result<Value> {
    attr::call(c, v, "xreplace", vec![d.clone()])
}
fn all() -> Value {
    Value::Slice(std::sync::Arc::new(crate::slice::Slice {
        start: Value::int(0),
        stop: Value::int(isize::MAX as i64),
        step: Value::int(1),
        original: None,
    }))
}
fn list_slice(c: &Ctx<'_>, v: &Value) -> Result<Value> {
    slot::get_item(c, v, &all())
}
fn columns(c: &Ctx<'_>, v: &Value, start: usize, end: usize) -> Result<Value> {
    let cols = Value::Slice(std::sync::Arc::new(crate::slice::Slice {
        start: Value::int(start as i64),
        stop: Value::int(end as i64),
        step: Value::int(1),
        original: None,
    }));
    slot::get_item(c, v, &Value::Tuple(vec![all(), cols]))
}
fn stacked(c: &Ctx<'_>, v: &[Value]) -> Result<Value> {
    let ctor = base::global_value(c, "sympy", "Matrix", Value::Builtin("_ph6_kane_matrix"))?;
    if !matches!(ctor, Value::Builtin("_ph6_kane_matrix")) {
        return base::construct(c, &ctor, vec![source_list(c, v.to_vec())?], vec![]);
    }
    let ms = v
        .iter()
        .map(|v| c.host.matrix(v))
        .collect::<Result<Vec<_>>>()?;
    py_matrix(
        c,
        bela_physics::mechanics::linearize::stack(&ms.iter().collect::<Vec<_>>())?,
    )
}
