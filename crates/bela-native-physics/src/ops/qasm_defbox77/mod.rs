//! Source's unsupported-box diagnostic, with a live print callable.
use crate::object::base;
use crate::op::{Op, Ty, pos, varargs};
use crate::{Args, Ctx, Result, Value};
fn defbox(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let print = base::global_value(
        c,
        "sympy.physics.quantum.qasm",
        "print",
        Value::Builtin("_qasm_print77"),
    )?;
    let args = Value::Tuple(a.varargs.clone());
    let prefix = "defbox not supported yet. Skipping: ";
    if matches!(print, Value::Builtin("_qasm_print77")) {
        c.host
            .print_line(&format!("{prefix} {}", c.host.to_str(&args)?))?;
    } else {
        base::construct(c, &print, vec![Value::Str(prefix.into()), args], vec![])?;
    }
    Ok(Value::None)
}
pub static QASM_DEFBOX: Op = Op::method(
    "Qasm.defbox",
    "sympy.physics.quantum.qasm.Qasm.defbox",
    "Qasm",
    &[pos("self", Ty::Any), varargs("args", Ty::Any)],
    Ty::Any,
    defbox,
)
.borrow_objects();
crate::register_ops! { QASM_DEFBOX }
