//! Canonical quantum commutators, distinct from second quantization.
use crate::op::{Op, Ty, pos};
use crate::{Args, Ctx, Result, Value};
fn eval(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    super::anti_eval103::evaluate_bracket(c, a, "sympy.physics.quantum.commutator", false)
}
pub static COMMUTATOR_EVAL: Op = Op::method(
    "quantum.Commutator.eval",
    "sympy.physics.quantum.commutator.Commutator.eval",
    "quantum.Commutator",
    &[pos("cls", Ty::Any), pos("a", Ty::Any), pos("b", Ty::Any)],
    Ty::Any,
    eval,
)
.bind_policy(crate::op::BindPolicy {
    diagnostic_name: Some("Commutator.eval"),
})
.classmethod()
.borrow_objects();
crate::register_ops! { COMMUTATOR_EVAL }
