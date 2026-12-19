//! Append first, then inspect initialization truth and write the live mapping.
use crate::error::NativeError;
use crate::object::{attr, dict, slot};
use crate::op::{Lit, Op, Ty, opt, pos};
use crate::{Args, Ctx, Result, Value};
fn qubit(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let labels = attr::get(c, &a.value(0), "labels")?;
    attr::call(c, &labels, "append", vec![a.value(1)])?;
    let init = a.value(2);
    if c.truthy(&init)? {
        let inits = attr::get(c, &a.value(0), "inits")?;
        let arg = a.value(1);
        slot::set_item(c, &inits, arg.clone(), init).map_err(|error| {
            // CPython 3.14 adds the outer key type at the dict-store site.
            // Keep this source operation exact without changing the object VM.
            if !c.host.exports_containers()
                && c.host.cpython_minor() >= 14
                && dict::of(&inits).is_some()
                && let NativeError::Core(bela_core::Error::Type(message)) = &error
                && message.starts_with("unhashable type: ")
            {
                return bela_core::Error::Type(format!(
                    "cannot use '{}' as a dict key ({message})",
                    c.host.type_name(&arg)
                ))
                .into();
            }
            error
        })?;
    }
    Ok(Value::None)
}
pub static QASM_QUBIT: Op = Op::method(
    "Qasm.qubit",
    "sympy.physics.quantum.qasm.Qasm.qubit",
    "Qasm",
    &[
        pos("self", Ty::Any),
        pos("arg", Ty::Any),
        opt("init", Ty::Any, Lit::None),
    ],
    Ty::Any,
    qubit,
)
.borrow_objects();
crate::register_ops! { QASM_QUBIT }
