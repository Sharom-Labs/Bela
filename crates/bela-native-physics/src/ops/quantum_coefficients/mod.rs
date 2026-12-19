//! Coefficient evaluation from live properties and real module replacements.
#[allow(unused_imports)]
use bela_physics::prelude::*;
use crate::op::{Op, Ty, pos, varkw};
use crate::{Args, Ctx, Result, Value};
fn doit(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let this = a.value(0);
    if ctx.truthy(&ctx.host.get_attr(&this, "is_symbolic")?)? {
        return Err(
            bela_core::Error::InvalidArgument("Coefficients must be numerical".into()).into(),
        );
    }
    let (function, fields): (&'static str, &[&str]) = match a.op.receiver {
        Some("CG") => ("clebsch_gordan", &["j1", "j2", "j3", "m1", "m2", "m3"]),
        Some("Wigner3j") => ("wigner_3j", &["j1", "j2", "j3", "m1", "m2", "m3"]),
        Some("Wigner6j") => ("wigner_6j", &["j1", "j2", "j12", "j3", "j", "j23"]),
        Some("Wigner9j") => (
            "wigner_9j",
            &["j1", "j2", "j12", "j3", "j4", "j34", "j13", "j24", "j"],
        ),
        _ => unreachable!(),
    };
    let actual = ctx
        .host
        .module_operation("sympy.physics.quantum.cg", function)?;
    let args = fields
        .iter()
        .map(|name| ctx.host.get_attr(&this, name))
        .collect::<Result<Vec<_>>>()?;
    if a.op.receiver == Some("Wigner9j") {
        // The standalone function's optional numerical-precision wrapper is
        // still Python. Its default identity is data, never a math callback.
        let canonical = ctx.host.module_value(
            "sympy.physics.quantum.cg",
            "_wigner_9j_default",
            Value::Builtin(function),
        )?;
        if ctx.host.is_builtin(&actual, function) || ctx.host.same_object(&actual, &canonical) {
            let args = args
                .iter()
                .map(|v| ctx.sympify_expr(v))
                .collect::<Result<Vec<_>>>()?;
            let args: [bela_core::Expr; 9] = args.try_into().expect("nine coefficient fields");
            return Ok(Value::Expr(ctx.core.wigner_9j(&args, None)?));
        }
        return ctx.call_value(&actual, args);
    }
    if !ctx.host.is_builtin(&actual, function) {
        return ctx.call_value(&actual, args);
    }
    let op = crate::find(function).expect("shared Wigner operation");
    op.run(
        ctx,
        &crate::bind::bind(op, args, Vec::<(&str, Value)>::new())?,
    )
}
macro_rules! coefficient {
    ($id:ident,$cls:literal) => {
        pub static $id: Op = Op::method(
            concat!($cls, ".doit"),
            concat!("sympy.physics.quantum.cg.", $cls, ".doit"),
            $cls,
            &[pos("self", Ty::Any), varkw("hints")],
            Ty::Any,
            doit,
        )
        .borrow_objects();
    };
}
coefficient!(CG_DOIT, "CG");
coefficient!(W3_DOIT, "Wigner3j");
coefficient!(W6_DOIT, "Wigner6j");
coefficient!(W9_DOIT, "Wigner9j");
