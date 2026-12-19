//! Quantum commutator evaluation, distinct from second quantization.
use crate::op::{Op, Ty, pos, varkw};
use crate::{Args, Ctx, Result, Value};
fn doit(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    super::anti_doit100::evaluate_commutator(c, a, "sympy.physics.quantum.commutator", false)
}
pub static COMMUTATOR_DOIT: Op = Op::method(
    "quantum.Commutator.doit",
    "sympy.physics.quantum.commutator.Commutator.doit",
    "quantum.Commutator",
    &[pos("self", Ty::Any), varkw("hints")],
    Ty::Any,
    doit,
)
.bind_policy(crate::op::BindPolicy {
    diagnostic_name: Some("Commutator.doit"),
})
.borrow_objects();
crate::register_ops! { COMMUTATOR_DOIT }
