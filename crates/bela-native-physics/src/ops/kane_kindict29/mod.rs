//! Kane's kinematic differential mapping through general attribute dispatch.
use crate::object::attr;
use crate::op::{Op, Ty, pos};
use crate::{Args, Ctx, Result, Value};
use bela_core::Error;

fn kindiffdict(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let this = a.value(0);
    if !c.host.truthy(&attr::get(c, &this, "_qdot_u_map")?)? {
        return Err(Error::Attribute(
            "Create an instance of KanesMethod with kinematic differential equations to use this method."
                .into(),
        )
        .into());
    }
    attr::get(c, &this, "_qdot_u_map")
}

pub static KINDIFFDICT: Op = Op::method(
    "KanesMethod.kindiffdict",
    "sympy.physics.mechanics.kane.KanesMethod.kindiffdict",
    "KanesMethod",
    &[pos("self", Ty::Any)],
    Ty::Any,
    kindiffdict,
)
.borrow_objects();

crate::register_ops! { KINDIFFDICT }
