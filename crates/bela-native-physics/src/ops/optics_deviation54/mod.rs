//! Optical deviation: existing portable math and live hosted source protocols.
#[allow(unused_imports)]
use bela_physics::prelude::*;
use crate::object::{attr, base, iter};
use crate::op::{Lit, Op, Ty, opt, pos};
use crate::{Args, Arith, Ctx, Result, Value, raw_ops};
const HOME: &str = "sympy.physics.optics.utils";
/// Capture a source global before evaluating its arguments.
fn global(c: &Ctx<'_>, name: &str) -> Result<Value> {
    base::global_value(c, HOME, name, Value::Class(name.into()))
}
/// Matrix lookup precedes any direction/normal property access.
fn matrix(c: &Ctx<'_>, value: &Value, property: Option<&str>) -> Result<Value> {
    let class = global(c, "Matrix")?;
    let value = if let Some(name) = property {
        attr::get(c, value, name)?
    } else {
        value.clone()
    };
    base::construct(c, &class, vec![value], vec![])
}
/// Source Euclidean norm, using ordered iteration and ordinary scalar slots.
fn norm(c: &Ctx<'_>, value: &Value) -> Result<Value> {
    let sqrt = global(c, "sqrt")?;
    let it = iter::of(c, value)?;
    let mut sum = Value::int(0);
    while let Some(item) = c.host.next_item(&it)? {
        let square = raw_ops::square(c, &item)?;
        sum = raw_ops::binary(c, Arith::Add, &sum, &square)?;
    }
    base::construct(c, &sqrt, vec![sum], vec![])
}
/// Preserve an overridden in-place division rather than forcing binary math.
fn divide(c: &Ctx<'_>, value: &Value, divisor: &Value) -> Result<Value> {
    if let Some(result) = c.host.inplace_operator("/", value, divisor)? {
        return Ok(result);
    }
    c.host.div(c.core, value, divisor)
}
/// Matrix, sequence and ray alternatives, in the source's check order.
fn vector(c: &Ctx<'_>, value: &Value, label: &str) -> Result<Value> {
    if c.host.instance_of(value, &global(c, "Matrix")?)? {
        return Ok(value.clone());
    }
    let sequence = global(c, "is_sequence")?;
    let is_seq = base::construct(c, &sequence, vec![value.clone()], vec![])?;
    if c.truthy(&is_seq)? {
        return matrix(c, value, None);
    }
    if c.host.instance_of(value, &global(c, "Ray3D")?)? {
        return matrix(c, value, Some("direction_ratio"));
    }
    Err(bela_core::Error::Type(format!("{label} should be a Matrix, Ray3D, or sequence")).into())
}
fn deviation(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let incident = a.value(0);
    let normal = a.value(3);
    let plane = a.value(4);
    if !c.host.runtime_mapping_keys() {
        let incoming = super::optical_media::incident(c, &incident, true)?;
        let n1 = super::optical_media::index(c, &a.value(1))?;
        let n2 = super::optical_media::index(c, &a.value(2))?;
        let normal = super::optical_media::incident(c, &normal, false)?;
        let plane = super::optical_media::incident(c, &plane, false)?;
        return Ok(c
            .core
            .optics_deviation(&incoming, &n1, &n2, &normal, &plane)?
            .map(Value::Expr)
            .unwrap_or(Value::None));
    }
    let refract = global(c, "refraction_angle")?;
    let mut refracted = base::construct(
        c,
        &refract,
        vec![incident.clone(), a.value(1), a.value(2)],
        vec![
            ("normal".into(), normal.clone()),
            ("plane".into(), plane.clone()),
        ],
    )?;
    let float = global(c, "Float")?;
    // The canonical Float facade currently reports ValueError for matrix/list
    // input. Its numeric protocol must reject those as TypeError here, as the
    // source constructor does. Do not normalize a caller's replacement Float.
    let canonical = base::global_value(
        c,
        "sympy.core.numbers",
        "Float",
        Value::Class("Float".into()),
    )?;
    let incidence_result = match base::construct(c, &float, vec![incident.clone()], vec![]) {
        Err(error) if c.host.same_object(&float, &canonical) && c.host.is_value_error(&error) => {
            match c.host.float(&incident) {
                Err(type_error) if c.host.is_type_error(&type_error) => Err(type_error),
                _ => Err(error),
            }
        }
        result => result,
    };
    let incidence = match incidence_result {
        Ok(v) => Some(v),
        Err(e) if c.host.is_type_error(&e) => None,
        Err(e) => return Err(e),
    };
    if let Some(angle) = incidence {
        return raw_ops::binary(
            c,
            Arith::Sub,
            &Value::Float(c.host.float(&refracted)?),
            &angle,
        );
    }
    let nonzero = c.host.rich_compare("!=", &refracted, &Value::int(0))?;
    if !c.truthy(&nonzero)? {
        return Ok(Value::None);
    }
    if c.host.instance_of(&refracted, &global(c, "Ray3D")?)? {
        refracted = matrix(c, &refracted, Some("direction_ratio"))?;
    }
    let mut incident = vector(c, &incident, "incident")?;
    let mut normal = if c.host.same_object(&plane, &Value::None) {
        vector(c, &normal, "normal")?
    } else {
        matrix(c, &plane, Some("normal_vector"))?
    };
    let mi = norm(c, &incident)?;
    let mn = norm(c, &normal)?;
    let mr = norm(c, &refracted)?;
    incident = divide(c, &incident, &mi)?;
    normal = divide(c, &normal, &mn)?;
    refracted = divide(c, &refracted, &mr)?;
    let acos = global(c, "acos")?;
    let dot = attr::call(c, &incident, "dot", vec![normal.clone()])?;
    let i = base::construct(c, &acos, vec![dot], vec![])?;
    let acos = global(c, "acos")?;
    let dot = attr::call(c, &refracted, "dot", vec![normal])?;
    let r = base::construct(c, &acos, vec![dot], vec![])?;
    raw_ops::binary(c, Arith::Sub, &i, &r)
}
pub static DEVIATION: Op = Op::function(
    "deviation",
    "sympy.physics.optics.utils.deviation",
    &[
        pos("incident", Ty::Any),
        pos("medium1", Ty::Any),
        pos("medium2", Ty::Any),
        opt("normal", Ty::Any, Lit::None),
        opt("plane", Ty::Any, Lit::None),
    ],
    Ty::Any,
    deviation,
)
.borrow_objects();
crate::register_ops! {DEVIATION}
