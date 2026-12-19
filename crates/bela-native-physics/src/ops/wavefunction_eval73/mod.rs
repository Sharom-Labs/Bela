//! Source's unconditional no-evaluation hook, with shared classmethod binding.
use crate::op::{Op, Ty, pos, varargs};
use crate::{Args, Ctx, Result, Value};
fn eval(_: &Ctx<'_>, _: &Args) -> Result<Value> {
    Ok(Value::None)
}
pub static WAVEFUNCTION_EVAL: Op = Op::method(
    "Wavefunction.eval",
    "sympy.physics.quantum.state.Wavefunction.eval",
    "Wavefunction",
    &[pos("self", Ty::Any), varargs("args", Ty::Any)],
    Ty::Any,
    eval,
)
.classmethod()
.borrow_objects();
crate::register_ops! { WAVEFUNCTION_EVAL }
