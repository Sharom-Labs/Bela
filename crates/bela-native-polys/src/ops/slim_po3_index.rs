//! Generator-index protocol of source-layout sparse parents.
#[allow(unused_imports)]
use crate::ValueExt as _;
use crate::object::{attr, base};
use crate::op::{Ty, pos};
use crate::{Args, Ctx, Op, Result, Value};
#[allow(unused_imports)]
use crate::{CtxPolysExt as _, HostPolysExt as _, ValueExt as _};
const MODULE: &str = "sympy.polys.rings";

pub static INDEX: Op = Op::method(
    "PolyRing.index",
    "sympy.polys.rings.PolyRing.index",
    "PolyRing",
    &[pos("self", Ty::Any), pos("gen", Ty::Any)],
    Ty::Any,
    index,
)
.borrow_objects();

fn instance(c: &Ctx<'_>, value: &Value, name: &'static str) -> Result<bool> {
    let function = base::global_value(c, MODULE, "isinstance", Value::Builtin("isinstance"))?;
    let mut class = base::global_value(c, MODULE, name, Value::Builtin(name))?;
    if matches!(class, Value::Builtin(_)) {
        class = Value::Class(name.into());
    }
    if matches!(function, Value::Builtin("isinstance")) {
        c.host.instance_of(value, &class)
    } else {
        let result = base::construct(c, &function, vec![value.clone(), class], vec![])?;
        c.host.truthy(&result)
    }
}
fn compare(c: &Ctx<'_>, op: &str, a: &Value, b: &Value) -> Result<bool> {
    c.host.truthy(&c.host.rich_compare(op, a, b)?)
}
fn invalid(c: &Ctx<'_>, prefix: &str, value: &Value) -> Result<Value> {
    Err(crate::NativeError::raised(
        c,
        MODULE,
        "ValueError",
        vec![Value::str(&format!("{prefix}{}", c.host.to_str(value)?))],
    ))
}
fn index(c: &Ctx<'_>, args: &Args) -> Result<Value> {
    let this = args.value(0);
    let value = args.value(1);
    // Preserve the detached carrier's existing live-peer comparison and
    // arbitrary-size integer policy; source instances use their own fields.
    if let Some((ring, false)) = crate::models::transport::ring(&(&this)) {
        return crate::ops::polys::parent_methods::index(c, ring, &value);
    }
    if c.host.same_object(&value, &Value::None) {
        return Ok(Value::int(
            if c.host.truthy(&attr::get(c, &this, "ngens")?)? {
                0
            } else {
                -1
            },
        ));
    }
    if instance(c, &value, "int")? {
        if compare(c, "<=", &Value::int(0), &value)?
            && compare(c, "<", &value, &attr::get(c, &this, "ngens")?)?
        {
            return Ok(value);
        }
        let negative = crate::raw_ops::negate(c, &attr::get(c, &this, "ngens")?)?;
        if compare(c, "<=", &negative, &value)? && compare(c, "<=", &value, &Value::int(-1))? {
            return crate::raw_ops::binary(
                c,
                crate::Arith::Sub,
                &crate::raw_ops::negate(c, &value)?,
                &Value::int(1),
            );
        }
        return invalid(c, "invalid generator index: ", &value);
    }
    let member = attr::call(c, &this, "is_element", vec![value.clone()])?;
    let field = if c.host.truthy(&member)? {
        "gens"
    } else if instance(c, &value, "str")? {
        "symbols"
    } else {
        return invalid(
            c,
            "expected a polynomial generator, an integer, a string or None, got ",
            &value,
        );
    };
    let result = (|| {
        let sequence = attr::get(c, &this, field)?;
        attr::call(c, &sequence, "index", vec![value.clone()])
    })();
    match result {
        Ok(index) => Ok(index),
        Err(error) => {
            let mut class =
                base::global_value(c, MODULE, "ValueError", Value::Builtin("ValueError"))?;
            if matches!(class, Value::Builtin(_)) {
                class = Value::Class("ValueError".into());
            }
            if !c.host.exception_matches(&error, &class)? {
                return Err(error);
            }
            invalid(c, "invalid generator: ", &value)
        }
    }
}
pub static FIELD_INDEX: Op = Op::method(
    "FracField.index",
    "sympy.polys.fields.FracField.index",
    "FracField",
    &[pos("self", Ty::Any), pos("gen", Ty::Any)],
    Ty::Any,
    |c, args| {
        let this = args.value(0);
        if match &(&this) {
            Value::Payload(__n16_payload_0)
                if crate::models::transport::RING
                    .borrow(&__n16_payload_0)
                    .is_some_and(|__n16_data| matches!(__n16_data, (_, true))) =>
            {
                let (_, true) = crate::models::transport::RING
                    .borrow(&__n16_payload_0)
                    .expect("checked descriptor")
                else {
                    unreachable!("checked owner pattern")
                };
                true
            }
            _ => false,
        } {
            return crate::ops::polys::parent_methods::field_index(c, args);
        }
        let generator = args.value(1);
        let member = attr::call(c, &this, "is_element", vec![generator.clone()])?;
        if c.host.truthy(&member)? {
            // Python resolves the outer callee before evaluating its argument.
            let ring = attr::get(c, &this, "ring")?;
            let index = attr::get(c, &ring, "index")?;
            let polynomial = attr::call(c, &generator, "to_poly", vec![])?;
            base::construct(c, &index, vec![polynomial], vec![])
        } else {
            let dtype = attr::get(c, &this, "dtype")?;
            let message = format!(
                "expected a {}, got {} instead",
                c.host.to_str(&dtype)?,
                c.host.to_str(&generator)?
            );
            Err(crate::NativeError::raised(
                c,
                "sympy.polys.fields",
                "ValueError",
                vec![Value::str(&message)],
            ))
        }
    },
)
.borrow_objects();
crate::register_ops! { INDEX, FIELD_INDEX }
