//! Core polynomial conversion methods, using the shared Poly constructor.
use crate::{
    Value,
    bind::{Args, bind},
    context::Ctx,
    error::Result,
    op::{Op, Ty, pos, varargs, varkw},
};

pub static EXPR_AS_POLY: Op = Op::method(
    "Expr.as_poly",
    "sympy.core.expr.Expr.as_poly",
    "Expr",
    &[
        pos("self", Ty::Basic),
        varargs("gens", Ty::Any),
        varkw("args"),
    ],
    Ty::Any,
    as_poly,
);
pub static EQ_AS_POLY: Op = Op::method(
    "Equality.as_poly",
    "sympy.core.relational.Equality.as_poly",
    "Equality",
    &[
        pos("self", Ty::Basic),
        varargs("gens", Ty::Any),
        varkw("kwargs"),
    ],
    Ty::Any,
    as_poly,
);
fn as_poly(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let value = if a.op.name == "Equality.as_poly" {
        let e = a.basic(c, 0)?;
        Value::Expr(c.core.sub(&e.args()[0], &e.args()[1])?)
    } else {
        a.value(0)
    };
    let mut args = vec![Value::Class("Poly".into()), value];
    args.extend(a.varargs.iter().cloned());
    let op = &crate::ops::polys::poly_new::POLY_NEW;
    match op.run(c, &bind(op, args, a.varkw.clone())?) {
        Ok(v) => Ok(v),
        Err(e)
            if matches!(
                crate::exception_class(&e),
                Some("PolynomialError" | "GeneratorsNeeded")
            ) =>
        {
            Ok(Value::None)
        }
        Err(e) => Err(e),
    }
}
