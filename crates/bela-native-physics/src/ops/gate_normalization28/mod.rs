//! Shared-table operations of `sympy.physics.quantum.gate` and related.
//!
//! Scaffolded by `just new-op`; registered by `register_ops!` below.

#![allow(clippy::unnecessary_wraps)]

use crate::bind::Args;
use crate::context::Ctx;
use crate::error::Result;
use crate::object::attr;
use crate::op::{Lit, Op, Ty, opt, pos};
use crate::value::Value;
use bela_core::Error;
use bela_physics::quantum::gate;

pub const MODULE: &str = "sympy.physics.quantum.gate";

/// `get_target_matrix(self, format='sympy')`
pub static HADAMARDGATE_GET_TARGET_MATRIX: Op = Op::method(
    "HadamardGate.get_target_matrix",
    "sympy.physics.quantum.gate.HadamardGate.get_target_matrix",
    "HadamardGate",
    &[
        pos("self", Ty::Any),
        opt("format", Ty::Any, Lit::Str("sympy")),
    ],
    Ty::Any,
    hadamardgate_get_target_matrix,
)
.borrow_objects()
.runtime_class(MODULE, "HadamardGate");

pub fn hadamardgate_get_target_matrix(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let name = if gate::normalization_enabled()? {
        "H"
    } else {
        "Hsqrt2"
    };
    super::gate_matrices27::cached(c, a, name)
}

crate::register_ops! {
    HADAMARDGATE_GET_TARGET_MATRIX,
    NORMALIZED,
    CGATE_GET_TARGET_MATRIX,
}

/// `normalized(normalize)`
pub static NORMALIZED: Op = Op::function(
    "normalized",
    "sympy.physics.quantum.gate.normalized",
    &[pos("normalize", Ty::Any)],
    Ty::Any,
    normalized,
)
.borrow_objects();

pub fn normalized(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    c.host
        .store_module_value(MODULE, "_normalized", a.value(0))?;
    gate::set_normalization_source(c.host.module_truth_source(MODULE, "_normalized", true)?);
    Ok(Value::None)
}

/// `get_target_matrix(self, format='sympy')`
pub static CGATE_GET_TARGET_MATRIX: Op = Op::method(
    "CGate.get_target_matrix",
    "sympy.physics.quantum.gate.CGate.get_target_matrix",
    "CGate",
    &[
        pos("self", Ty::Any),
        opt("format", Ty::Any, Lit::Str("sympy")),
    ],
    Ty::Any,
    cgate_get_target_matrix,
)
.borrow_objects()
.runtime_class(MODULE, "CGate");

pub fn cgate_get_target_matrix(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let target = attr::get(c, &a.value(0), "gate")?;
    // Gate's abstract stub has no mathematical body and stays out of the
    // coverage denominator. Preserve its exception on canonical C targets;
    // no default frontend mathematical callback is involved.
    if !c.host.exports_containers()
        && let Value::Expr(e) = &target
        && let Some(info) = bela_physics::quantum::registry::info(e)
        && info.is(bela_physics::quantum::QRole::Gate)
        && !info.roles.iter().any(|role| {
            crate::methods_of(role.name())
                .any(|op| op.name.rsplit('.').next() == Some("get_target_matrix"))
        })
        && !info.defines("get_target_matrix")
        && !info.defines("__getattribute__")
    {
        return Err(
            Error::NotImplemented("get_target_matrix is not implemented in Gate.".into()).into(),
        );
    }
    crate::method_dispatch::call(c, &target, "get_target_matrix", vec![a.value(1)])
}
