//! Copies of the existing mutable polynomial/fraction coefficient graphs.
use crate::{
    Args, Ctx, Op, Result, Value,
    op::{Ty, pos},
};
#[allow(unused_imports)]
use crate::{CtxPolysExt as _, HostPolysExt as _, ValueExt as _};

pub static POLYELEMENT_COPY: Op = Op::method(
    "PolyElement.copy",
    "sympy.polys.rings.PolyElement.copy",
    "PolyElement",
    &[pos("self", Ty::Any)],
    Ty::Any,
    |c, a| copy(c, a, false),
)
.borrow_objects();
pub static FRACELEMENT_COPY: Op = Op::method(
    "FracElement.copy",
    "sympy.polys.fields.FracElement.copy",
    "FracElement",
    &[pos("self", Ty::Any)],
    Ty::Any,
    |c, a| copy(c, a, true),
)
.borrow_objects();
fn copy(c: &Ctx<'_>, a: &Args, field: bool) -> Result<Value> {
    let value = a.value(0);
    let source = match &value {
        Value::Shared(_) => crate::object::instance::of(&value).is_some(),
        Value::Foreign(_) => c.host.exports_containers(),
        _ => false,
    };
    if source {
        return if field {
            super::fraction_element_general14::fracelement_copy(c, a)
        } else {
            super::sparse_element_general14::polyelement_copy(c, a)
        };
    }
    let op = &super::element_state::COPY;
    op.run(
        c,
        &crate::bind(op, vec![a.value(0)], Vec::<(String, Value)>::new())?,
    )
}
crate::register_ops! { POLYELEMENT_COPY, FRACELEMENT_COPY }
