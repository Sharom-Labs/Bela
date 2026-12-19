//! Shared-table operations of `sympy.physics.control.lti` and related.
//!
//! Scaffolded by `just new-op`; registered by `register_ops!` below.
#[allow(unused_imports)]
use bela_physics::prelude::*;

use crate::bind::Args;
use crate::context::Ctx;
use crate::error::Result;
use crate::op::{Op, Ty, pos};
use crate::value::Value;
use bela_core::Error;

/// `phase_margin(system)`
pub static PHASE_MARGIN: Op = Op::function(
    "phase_margin",
    "sympy.physics.control.lti.phase_margin",
    &[pos("system", Ty::Any)],
    Ty::Any,
    phase_margin,
);

fn phase_margin(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let system = a.basic(c, 0).map_err(|_| {
        Error::InvalidArgument("Margins are only applicable for SISO LTI systems.".into())
    })?;
    Ok(Value::Expr(c.core.control_margin(&system, true)?))
}

/// `doit(self)`
pub static PIDCONTROLLER_DOIT: Op = Op::method(
    "PIDController.doit",
    "sympy.physics.control.lti.PIDController.doit",
    "PIDController",
    &[pos("self", Ty::Any)],
    Ty::Any,
    pidcontroller_doit,
)
.borrow_objects();

fn pidcontroller_doit(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let receiver = a.value(0);
    let fields = if !c.host.runtime_mapping_keys()
        && let Value::Expr(node) = &receiver
    {
        let (num, den, var) = c.core.control_tf_parts(node)?;
        [num, den, var].map(|value| Value::Expr(value.clone()))
    } else {
        [
            c.host.borrow_attr(&receiver, "num")?,
            c.host.borrow_attr(&receiver, "den")?,
            c.host.borrow_attr(&receiver, "var")?,
        ]
    };
    let class = c.host.module_value(
        "sympy.physics.control.lti",
        "TransferFunction",
        Value::Class("TransferFunction".into()),
    )?;
    super::control_factories7::finish(
        c,
        &class,
        fields[0].clone(),
        fields[1].clone(),
        fields[2].clone(),
    )
}

crate::register_ops! {
    PHASE_MARGIN,
    PIDCONTROLLER_DOIT,
}
