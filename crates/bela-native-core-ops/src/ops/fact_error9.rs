//! The source contradiction exception formatter, including unpacking errors.
//! The exception itself remains the ordinary ValueError subclass (G6).
use crate::object::attr;
use crate::op::{Ty, pos};
use crate::{Args, Ctx, Op, Result, Value};

crate::register_ops! { INCONSISTENTASSUMPTIONS_DUNDER_STR, }

pub static INCONSISTENTASSUMPTIONS_DUNDER_STR: Op = Op::method(
    "InconsistentAssumptions.__str__",
    "sympy.core.facts.InconsistentAssumptions.__str__",
    "InconsistentAssumptions",
    &[pos("self", Ty::Any)],
    Ty::Any,
    str_,
)
.borrow_objects();

pub fn str_(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let fields = super::fact_kb9::unpack(c, &attr::get(c, &a.value(0), "args")?, 3)?;
    if c.host.exports_containers() {
        c.host.call_method_preserving(
            &Value::str("%s, %s=%s"),
            "__mod__",
            vec![Value::Tuple(fields)],
            vec![],
        )
    } else {
        Ok(Value::str(&format!(
            "{}, {}={}",
            super::fact_kb9::source_str(c, &fields[0])?,
            super::fact_kb9::source_str(c, &fields[1])?,
            super::fact_kb9::source_str(c, &fields[2])?,
        )))
    }
}
