//! The code printers' output wrappers share the existing formatting kernels.
use crate::op::{Op, Ty, pos, varkw};
use crate::{Args, Ctx, Result, Value};

fn output(c: &Ctx<'_>, a: &Args, module: &str, function: &'static str) -> Result<Value> {
    let actual = c.host.module_operation(module, function)?;
    let result = if c.host.is_builtin(&actual, function) {
        let op = crate::find(function).expect("shared code printer");
        op.run(
            c,
            &crate::bind::bind(op, vec![a.value(0)], a.varkw.clone())?,
        )?
    } else {
        c.host.call_kw(&actual, vec![a.value(0)], a.varkw.clone())?
    };
    c.host.print_line(&c.host.to_str(&result)?)?;
    Ok(Value::None)
}

macro_rules! output {
    ($id:ident, $module:literal, $name:literal, $function:literal) => {
        pub static $id: Op = Op::function(
            $name,
            concat!("sympy.printing.", $module, ".", $name),
            &[pos("expr", Ty::Any), varkw("settings")],
            Ty::Any,
            |c, a| output(c, a, concat!("sympy.printing.", $module), $function),
        )
        .borrow_objects();
    };
}
output!(RUST, "codeprinter", "print_rust_code", "rust_code");
output!(GLSL, "glsl", "print_glsl", "glsl_code");
output!(JS, "jscode", "print_jscode", "jscode");
output!(JULIA, "julia", "print_julia_code", "julia_code");
output!(MAPLE, "maple", "print_maple_code", "maple_code");
output!(OCTAVE, "octave", "print_octave_code", "octave_code");
output!(R, "rcode", "print_rcode", "rcode");
