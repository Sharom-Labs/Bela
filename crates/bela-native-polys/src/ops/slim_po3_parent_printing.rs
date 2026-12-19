//! Sparse parent display over canonical source fields. Staged with the coupled
//! family: retained intrinsic views still own their protocol bindings for now.
use crate::object::{attr, iter};
use crate::op::{Ty, pos};
use crate::{Ctx, Op, Result, Value};

fn describe(c: &Ctx<'_>, receiver: &Value, field: bool) -> Result<Value> {
    let symbols = attr::get(c, receiver, "symbols")?;
    let symbols = iter::items(c, &symbols)?
        .iter()
        .map(|symbol| c.host.to_str(symbol))
        .collect::<Result<Vec<_>>>()?;
    let domain = attr::get(c, receiver, "domain")?;
    let order = attr::get(c, receiver, "order")?;
    Ok(Value::str(&format!(
        "{} in {} over {} with {} order",
        if field { "Rational function field" } else { "Polynomial ring" },
        symbols.join(", "),
        c.host.to_str(&domain)?,
        c.host.to_str(&order)?,
    )))
}
macro_rules! display {
    ($id:ident, $class:literal, $module:literal, $method:literal, $field:expr) => {
        pub static $id: Op = Op::method(
            concat!($class, ".", $method),
            concat!("sympy.polys.", $module, ".", $class, ".", $method),
            $class,
            &[pos("self", Ty::Any)],
            Ty::Any,
            |c, a| describe(c, &a.value(0), $field),
        ).borrow_objects();
    };
}
display!(RING_STR, "PolyRing", "rings", "__str__", false);
display!(RING_REPR, "PolyRing", "rings", "__repr__", false);
display!(FIELD_STR, "FracField", "fields", "__str__", true);
display!(FIELD_REPR, "FracField", "fields", "__repr__", true);


crate::register_ops! { RING_STR, RING_REPR, FIELD_STR, FIELD_REPR, }
