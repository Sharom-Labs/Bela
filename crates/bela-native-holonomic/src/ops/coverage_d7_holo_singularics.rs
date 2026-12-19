//! Holonomic initial-condition classification over the live y0 attribute.
use crate::object::{attr, base};
use crate::op::{Op, Ty, pos};
use crate::{Args, Ctx, Result, Value};

const MODULE: &str = "sympy.holonomic.holonomic";

pub static HOLONOMICFUNCTION_IS_SINGULARICS: Op = Op::method(
    "HolonomicFunction.is_singularics",
    "sympy.holonomic.holonomic.HolonomicFunction.is_singularics",
    "HolonomicFunction",
    &[pos("self", Ty::Any)],
    Ty::Any,
    is_singularics,
)
.borrow_objects();

crate::register_ops! { HOLONOMICFUNCTION_IS_SINGULARICS, }

fn is_kind(c: &Ctx<'_>, this: &Value, kind: &'static str) -> Result<bool> {
    if !c.host.exports_containers() {
        let y0 = attr::get(c, this, "y0")?;
        return c.host.builtin_type_is(&y0, kind, false);
    }
    // Source evaluation order: function, attribute, then class binding.
    let function = base::global_value(c, MODULE, "isinstance", Value::Builtin("isinstance"))?;
    let y0 = attr::get(c, this, "y0")?;
    let class = base::global_value(c, MODULE, kind, Value::Builtin(kind))?;
    let answer = base::construct(c, &function, vec![y0, class], vec![])?;
    c.truthy(&answer)
}

fn is_singularics(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    if is_kind(c, &a.value(0), "dict")? {
        Ok(Value::Bool(true))
    } else if is_kind(c, &a.value(0), "list")? {
        Ok(Value::Bool(false))
    } else {
        Ok(Value::None)
    }
}
