//! The canonical infinity point and the source's live constructor binding.
use crate::op::{Op, Ty, pos};
use crate::runtime_object::RuntimeObject;
use crate::{Args, Ctx, Result, Value};
use std::sync::Arc;
use bela_ntheory::elliptic::Point;

const MODULE: &str = "sympy.ntheory.elliptic_curve";
const POINT: &str = "sympy.ntheory.elliptic_curve.EllipticCurvePoint";
const CURVE: &str = "sympy.ntheory.elliptic_curve.EllipticCurve";

pub static INFINITY: Op = Op::method(
    "EllipticCurvePoint.point_at_infinity",
    "sympy.ntheory.elliptic_curve.EllipticCurvePoint.point_at_infinity",
    "EllipticCurvePoint",
    &[pos("curve", Ty::Any)],
    Ty::Any,
    infinity,
)
.staticmethod()
.borrow_objects();
crate::register_ops! { INFINITY }

fn constructor(c: &Ctx<'_>) -> Result<Value> {
    match c
        .host
        .module_namespace_value(MODULE, "EllipticCurvePoint", Value::None)
    {
        Ok(value) => Ok(value),
        Err(error)
            if c.host
                .exception_matches(&error, &Value::Class("builtins.NameError".into()))? =>
        {
            c.host
                .module_namespace_value("builtins", "EllipticCurvePoint", Value::None)
        }
        Err(error) => Err(error),
    }
}
fn infinity(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let curve = a.value(0);
    if c.host.exports_containers() {
        let class = constructor(c)?;
        return c.host.call_kw_preserving(
            &class,
            vec![Value::int(0), Value::int(1), Value::int(0), curve],
            vec![],
        );
    }
    // C already transports curve/point constructor fields through this codec.
    // Project the existing engine point into that carrier, retaining the curve;
    // do not invent an independent mathematical point or mutable record model.
    let Value::RuntimeObject(object) = &curve else {
        c.host.get_attr(&curve, "_domain")?;
        return Err(bela_core::Error::Type("expected an elliptic curve".into()).into());
    };
    if object.class != CURVE {
        c.host.get_attr(&curve, "_domain")?;
        return Err(bela_core::Error::Type("expected an elliptic curve".into()).into());
    }
    let point = Point::infinity();
    let coordinate = |value: num_rational::BigRational| Value::Int(value.to_integer().into());
    Ok(Value::RuntimeObject(Arc::new(RuntimeObject {
        class: POINT.into(),
        fields: vec![
            ("x".into(), coordinate(point.x)),
            ("y".into(), coordinate(point.y)),
            ("z".into(), coordinate(point.z)),
            ("curve".into(), curve),
        ],
        text: Some("O".into()),
        original: None,
    })))
}

static REPR: crate::runtime_object::Repr = crate::runtime_object::Repr {
    class: POINT,
    repr: |object| {
        let c = crate::protocols::native_ctx();
        if c.host.eq(&object.attribute("z")?, &Value::int(0))? {
            return Ok("O".into());
        }
        // Preserve the pre-existing codec representation for other snapshots.
        Ok(format!("{}({:?})", object.class, object.fields))
    },
};
crate::register_runtime_object_reprs! { REPR }
