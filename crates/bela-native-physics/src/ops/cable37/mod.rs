//! Cable length and load-state mutation, including verified source corrections.
use crate::object::{attr, dict, slot};
use crate::op::{Op, Ty, pos, varargs};
use crate::{Args, Arith, Ctx, Result, Value, raw_ops};
use bela_core::Error;
fn apply_length(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let this = a.value(0);
    let left = attr::get(c, &this, "_left_support")?;
    let lx = slot::get_item(c, &left, &Value::int(0))?;
    let right = attr::get(c, &this, "_right_support")?;
    let rx = slot::get_item(c, &right, &Value::int(0))?;
    let dx = raw_ops::binary(c, Arith::Sub, &lx, &rx)?;
    let dx = raw_ops::square(c, &dx)?;
    let left = attr::get(c, &this, "_left_support")?;
    let ly = slot::get_item(c, &left, &Value::int(1))?;
    let right = attr::get(c, &this, "_right_support")?;
    let ry = slot::get_item(c, &right, &Value::int(1))?;
    let dy = raw_ops::binary(c, Arith::Sub, &ly, &ry)?;
    let dy = raw_ops::square(c, &dy)?;
    // Euclidean separation adds squared coordinate differences (source typo).
    let square = raw_ops::binary(c, Arith::Add, &dx, &dy)?;
    let half = Value::Float(0.5);
    let distance = if let Some(value) = c.host.binary_object("**", &square, &half)? {
        value
    } else {
        match &square {
            Value::Int(n) => {
                let n = n.to_string().parse::<f64>().unwrap_or(f64::INFINITY);
                if !n.is_finite() {
                    return Err(Error::Overflow("int too large to convert to float".into()).into());
                }
                Value::Float(n.powf(0.5))
            }
            Value::Float(n) => Value::Float(n.powf(0.5)),
            _ => Value::Expr(c.core.pow(&c.convert(&square)?, &c.sympify_expr(&half)?)?),
        }
    };
    let length = a.value(1);
    let too_short = c.host.compare("<", &length, &distance)?;
    if too_short {
        return Err(Error::InvalidArgument(
            "length should not be less than the distance between the supports".into(),
        )
        .into());
    }
    attr::set(c, &this, "_length", length)?;
    Ok(Value::None)
}
/// Remove through the mapping's own method, or an existing native dict owner.
fn pop(c: &Ctx<'_>, mapping: &Value, key: Value) -> Result<Value> {
    if !c.host.exports_containers()
        && let Some(owner) = dict::of(mapping)
    {
        return dict::pop(c, &owner, &key, None);
    }
    attr::call(c, mapping, "pop", vec![key])
}
fn remove_loads(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let this = a.value(0);
    for key in &a.varargs {
        let positions = attr::get(c, &this, "_loads_position")?;
        let distributed = slot::len(c, &positions)? == 0;
        let kind = if distributed {
            "distributed"
        } else {
            "point_load"
        };
        let loads = attr::get(c, &this, "_loads")?;
        let mapping = slot::get_item(c, &loads, &Value::str(kind))?;
        if !slot::contains(c, &mapping, key)? {
            let prefix = Value::str("Error removing load ");
            let message = if let Some(v) = c.host.binary_object("+", &prefix, key)? {
                v
            } else if let Value::Str(label) = key {
                Value::str(&format!("Error removing load {label}"))
            } else {
                return Err(Error::Type(format!(
                    "can only concatenate str (not \"{}\") to str",
                    c.host.type_name(key)
                ))
                .into());
            };
            let message = if let Value::Str(text) = &message {
                Value::str(&format!("{text}: no such load exists"))
            } else {
                raw_ops::binary(
                    c,
                    Arith::Add,
                    &message,
                    &Value::str(": no such load exists"),
                )?
            };
            return Err(Error::InvalidArgument(c.host.to_str(&message)?).into());
        }
        let loads = attr::get(c, &this, "_loads")?;
        // Correct source's 'disrtibuted' spelling; preserve the live lookup.
        let mapping = slot::get_item(c, &loads, &Value::str(kind))?;
        pop(c, &mapping, key.clone())?;
        if !distributed {
            let positions = attr::get(c, &this, "_loads_position")?;
            pop(c, &positions, key.clone())?;
        }
    }
    Ok(Value::None)
}
pub static APPLY_LENGTH: Op = Op::method(
    "Cable.apply_length",
    "sympy.physics.continuum_mechanics.cable.Cable.apply_length",
    "Cable",
    &[pos("self", Ty::Any), pos("length", Ty::Any)],
    Ty::Any,
    apply_length,
)
.borrow_objects();
pub static REMOVE_LOADS: Op = Op::method(
    "Cable.remove_loads",
    "sympy.physics.continuum_mechanics.cable.Cable.remove_loads",
    "Cable",
    &[pos("self", Ty::Any), varargs("args", Ty::Any)],
    Ty::Any,
    remove_loads,
)
.borrow_objects();
crate::register_ops! {APPLY_LENGTH,REMOVE_LOADS}
